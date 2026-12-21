//! A news reader, a small app on i3tui-app: feeds, the articles of the one
//! chosen, the chosen article's fields, and a timeline of the feed's
//! articles. Its session is kept.
//!
//! `j` / `k` choose a feed or an article, and the panes beside follow.
//! In the article, `l` / `h` open and close. `$mod+arrows` between panes;
//! `$mod+o s q` quits.
//!
//! Each pane hosts its own tree of components. They share the choice
//! through [`NEWS`], and the panes that follow it look at it four times
//! a second.
#![allow(
    clippy::disallowed_methods,
    reason = "tests and examples write as they like"
)]
#![allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "a function component takes its props by reference"
)]

#[path = "../support/mod.rs"]
mod support;

use std::cell::RefCell;
use std::time::Duration;

use chrono::DateTime;
use i3tui_components::{Border, Column, Inspector, List, ListItem, Span, StreamTable, Timeline};
use i3tui_kernel::{Cx, Element, component};
use serde_json::json;
use support::{Demo, Registry, pane};

/// An article: its feed, title, author, when, and a summary.
struct Article {
    feed: usize,
    title: &'static str,
    author: &'static str,
    at: i64,
    summary: &'static str,
}

/// The feeds.
const FEEDS: [&str; 3] = ["Energy", "Shipping", "Markets"];

/// 2026-11-20, 00:00 UTC.
const START: i64 = 20_777 * 86_400;

/// The articles, by feed and time.
fn articles() -> Vec<Article> {
    let hours = |day: i64, hour: i64| START + day * 86_400 + hour * 3_600;
    vec![
        Article {
            feed: 0,
            title: "LNG supply pact signed",
            author: "A. Bello",
            at: hours(0, 9),
            summary: "Nigeria agrees a ten-year LNG supply deal.",
        },
        Article {
            feed: 0,
            title: "Grid tender reopened",
            author: "K. Osei",
            at: hours(1, 14),
            summary: "The tender for the northern grid opens again after a challenge.",
        },
        Article {
            feed: 0,
            title: "Oil at a three-week low",
            author: "M. Ruiz",
            at: hours(3, 8),
            summary: "Brent falls on weaker demand from Asia.",
        },
        Article {
            feed: 0,
            title: "Minister backs port deal",
            author: "A. Bello",
            at: hours(5, 11),
            summary: "The energy minister backs the Lagos port expansion.",
        },
        Article {
            feed: 1,
            title: "Maersk reroutes sailings",
            author: "J. Hart",
            at: hours(0, 7),
            summary: "Asia–Europe services go round the Cape.",
        },
        Article {
            feed: 1,
            title: "Santos strike talks resume",
            author: "L. Costa",
            at: hours(2, 16),
            summary: "Dockers and terminal owners meet again.",
        },
        Article {
            feed: 1,
            title: "Triple E fleet idles",
            author: "J. Hart",
            at: hours(4, 10),
            summary: "Ten ultra-large ships wait off the coast.",
        },
        Article {
            feed: 2,
            title: "China freight index rises",
            author: "W. Liu",
            at: hours(1, 9),
            summary: "The index rises for a third week.",
        },
        Article {
            feed: 2,
            title: "Rand steady",
            author: "P. Dube",
            at: hours(6, 15),
            summary: "The rand holds as gold firms.",
        },
    ]
}

/// The feed and the article chosen, and how many times that changed.
#[derive(Clone, Copy, Default, PartialEq)]
struct Chosen {
    feed: usize,
    article: usize,
    version: u64,
}

thread_local! {
    /// The articles, the same each time.
    static ARTICLES: Vec<Article> = articles();
    /// What the panes share.
    static NEWS: RefCell<Chosen> = RefCell::new(Chosen::default());
}

/// The choice, looked at four times a second: a pane that follows it is
/// drawn again when it changes.
fn use_chosen(cx: &mut Cx) -> Chosen {
    cx.use_tick(Duration::from_millis(250));
    NEWS.with(|news| *news.borrow())
}

/// Feed `feed`'s articles, by their place.
fn of_feed(feed: usize) -> Vec<usize> {
    ARTICLES.with(|all| (0..all.len()).filter(|at| all[*at].feed == feed).collect())
}

/// `at` as a date and a time, in UTC.
fn when(at: i64) -> String {
    DateTime::from_timestamp(at, 0)
        .map_or_else(String::new, |at| at.format("%Y-%m-%d %H:%M").to_string())
}

/// The feeds: choosing one chooses its first article too.
fn feeds() -> List {
    List::new(
        FEEDS
            .iter()
            .enumerate()
            .map(|(at, feed)| ListItem::new(*feed).key(at.to_string())),
    )
    .on_select(|key| {
        let feed = key.parse().unwrap_or(0);
        NEWS.with(|news| {
            let mut news = news.borrow_mut();
            news.feed = feed;
            news.article = of_feed(feed).first().copied().unwrap_or(0);
            news.version += 1;
        });
    })
    .border(Border::None)
}

/// The chosen feed's articles.
fn articles_pane(cx: &mut Cx, _: &()) -> Element {
    let chosen = use_chosen(cx);
    let rows = ARTICLES.with(|all| {
        of_feed(chosen.feed)
            .into_iter()
            .map(|at| {
                let article = &all[at];
                json!({"key": at.to_string(), "title": article.title, "published": when(article.at)})
            })
            .collect::<Vec<_>>()
    });
    StreamTable::new([Column::new("Title").fill(), Column::new("Published")])
        .rows(rows)
        .on_select(|key| {
            if let Ok(at) = key.parse() {
                NEWS.with(|news| {
                    let mut news = news.borrow_mut();
                    news.article = at;
                    news.version += 1;
                });
            }
        })
        .border(Border::None)
        .into()
}

/// The chosen article's fields.
fn article_pane(cx: &mut Cx, _: &()) -> Element {
    let chosen = use_chosen(cx);
    let fields = ARTICLES.with(|all| {
        all.get(chosen.article).map(|article| {
            json!({
                "title": article.title,
                "feed": FEEDS[article.feed],
                "author": article.author,
                "published": when(article.at),
                "summary": article.summary,
            })
        })
    });
    Inspector::new(fields.unwrap_or_default())
        .title("article")
        .border(Border::None)
        .into()
}

/// The chosen feed's articles on a timeline of the week.
fn timeline_pane(cx: &mut Cx, _: &()) -> Element {
    let chosen = use_chosen(cx);
    let time = |at: i64| {
        DateTime::from_timestamp(at, 0)
            .unwrap_or_default()
            .naive_utc()
    };
    let spans: Vec<Span> = ARTICLES.with(|all| {
        of_feed(chosen.feed)
            .into_iter()
            .map(|at| Span::at(all[at].title, time(all[at].at)).key(at.to_string()))
            .collect()
    });
    Timeline::new(spans)
        .window(time(START), time(START + 7 * 86_400))
        .title(FEEDS[chosen.feed].to_lowercase())
        .border(Border::None)
        .into()
}

fn main() {
    let registry = Registry::new(vec![
        ("feeds", "feeds", |_| Box::new(pane("feeds", feeds()))),
        ("articles", "articles", |_| {
            Box::new(pane("articles", component(articles_pane, ())))
        }),
        ("article", "article", |_| {
            Box::new(pane("article", component(article_pane, ())))
        }),
        ("timeline", "timeline", |_| {
            Box::new(pane("timeline", component(timeline_pane, ())))
        }),
    ]);
    let mut demo = Demo::new(
        registry,
        "",
        "news: j/k feeds and articles · Alt+arrows panes · Alt+o s q quits",
    );
    if !demo.with_session("i3tui-example-news.json") {
        demo.command("open feeds");
        demo.command("open articles");
        demo.command("split v");
        demo.command("open article");
        demo.command("focus parent");
        demo.command("open timeline");
        demo.command("focus left");
        demo.command("focus left");
    }
    demo.run();
}
