use futures::*;
use indicatif::ProgressBar;
use regex::Regex;
use scraper::Html;
use scraper::Selector;
use std::env;
use std::fs::File;
use std::io::BufReader;
use std::io::prelude::*;
use std::sync::Arc;
use tokio::sync::Mutex;

#[allow(dead_code)]
#[derive(Debug)]
enum Line {
    Text {
        idx: usize,
        content: String,
    },
    UntitledLink {
        idx: usize,
        header: String,
        link: String,
    },
    TitledLink {
        idx: usize,
        header: String,
        link: String,
        title: String,
    },
    Unexpected {
        idx: usize,
    },
}

fn classify_line(log_file: &mut File, bar: &mut ProgressBar, idx: usize, line: String) -> Line {
    //     1       2           3          4        5       6          7       8        9
    let regex =
        r"^( *\-\ )(https\:\/\/(.*)|\[\]\((.*)\)|\[(.*)\]\((.*)\)|\[\[(.*)\]\[(.*)\]\]|(.*))$";
    let regex = Regex::new(regex).unwrap();

    let captures = regex.captures(&line);
    bar.inc(1);
    match captures {
        None => Line::Text { idx, content: line },
        Some(capture) => {
            let c0 = capture.get(0);
            let c1 = capture.get(1);
            let c2 = capture.get(2);
            let c3 = capture.get(3);
            let c4 = capture.get(4);
            let c5 = capture.get(5);
            let c6 = capture.get(6);
            let c7 = capture.get(7);
            let c8 = capture.get(8);
            let c9 = capture.get(9);

            if c3.is_some() {
                let header = String::from(c1.unwrap().as_str());
                let link = String::from(c2.unwrap().as_str());
                Line::UntitledLink { idx, header, link }
            } else if let Some(link) = c4 {
                let header = String::from(c1.unwrap().as_str());
                let link = String::from(link.as_str());
                Line::UntitledLink { idx, header, link }
            } else if let Some(title) = c5 {
                let header = String::from(c1.unwrap().as_str());
                let link = String::from(c6.unwrap().as_str());
                let title = String::from(title.as_str());
                Line::TitledLink {
                    idx,
                    header,
                    link,
                    title,
                }
            } else if let Some(link) = c7 {
                let header = String::from(c1.unwrap().as_str());
                let link = String::from(link.as_str());
                let title = String::from(c8.unwrap().as_str());
                Line::TitledLink {
                    idx,
                    header,
                    link,
                    title,
                }
            } else if c9.is_some() {
                let content = String::from(c0.unwrap().as_str());
                Line::Text { idx, content }
            } else {
                let fmt_args = format_args!(
                    "{}: Unexpected error while processing line: {:?}\n",
                    idx, line
                );
                log_file
                    .write_fmt(fmt_args)
                    .expect("Unexpected error while writing to log file");
                Line::Unexpected { idx }
            }
        }
    }
}

async fn complete_title(log_file: Arc<Mutex<File>>, line: Line) -> Line {
    if let Line::UntitledLink { idx, header, link } = line {
        match get_title(&link).await {
            Ok(title) => Line::TitledLink {
                idx,
                header,
                link,
                title,
            },
            Err(error) => {
                let fmt_args = format_args!("{}: {}: {}\n", idx, error, link);
                log_file
                    .lock()
                    .await
                    .write_fmt(fmt_args)
                    .expect("Unexpected error while writing to log file");
                let mut title = String::from("TITLE UNKNOWN: ");
                title.push_str(&error);
                Line::TitledLink {
                    idx,
                    header,
                    link,
                    title,
                }
            }
        }
    } else {
        line
    }
}

async fn get_title(link: &str) -> Result<String, String> {
    if link.starts_with("https://news.ycombinator.com") {
        return Ok(String::from("HN"))
    }
    if link.starts_with("https://x.     com") {
        return Ok(String::from("X/Twitter"))
    }
    if link.starts_with("https://www.reddit.com") {
        return Ok(String::from("Reddit"))
    }
    let response = reqwest::get(link)
        .await
        .map_err(|_e| String::from("Unknown error while fetching page"))?;
    if response.status().is_success() {
        let body = response
            .text()
            .await
            .map_err(|_e| String::from("Unknown error while fetching body"))?;
        let document = Html::parse_document(&body);
        let selector = Selector::parse("title").unwrap();
        match document.select(&selector).next() {
            Some(node) => {
                let title = node.inner_html().trim().replace('\n', "");
                Ok(title)
            }
            None => Err(String::from("No title found")),
        }
    } else {
        let reason = response.status().canonical_reason().unwrap_or("");
        let mut err_msg = String::new();
        err_msg.push_str(response.status().as_str());
        err_msg.push(' ');
        err_msg.push_str(reason);
        Err(err_msg)
    }
}

async fn write_line(output_file: Arc<Mutex<File>>, line: Line) {
    match line {
        Line::Text { idx: _, content } => {
            let fmt_args = format_args!("{}\n", content);
            output_file
                .lock()
                .await
                .write_fmt(fmt_args)
                .expect("Unexpected error while writing to output file");
        }
        Line::TitledLink {
            idx: _,
            header,
            link,
            title,
        } => {
            let fmt_args = format_args!("{}[{}]({})\n", header, title, link);
            output_file
                .lock()
                .await
                .write_fmt(fmt_args)
                .expect("Unexpected error while writing to output file");
        }
        Line::UntitledLink {
            idx: _,
            header,
            link,
        } => {
            let fmt_args = format_args!("{}[Unknown title]({})\n", header, link);
            output_file
                .lock()
                .await
                .write_fmt(fmt_args)
                .expect("Unexpected error while writing to output file");
        }
        Line::Unexpected { idx } => {
            let fmt_args = format_args!("{}: Error processing line\n", idx);
            output_file
                .lock()
                .await
                .write_fmt(fmt_args)
                .expect("Unexpected error while writing to output file");
        }
    };
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().collect();
    let default_input_path =
        &String::from("/Users/igaray/src/personal/hoh/pkb/src/private/bookmarks/unsorted.md");
    let default_output_path = &String::from("output.md");
    let default_log_path = &String::from("bmcleaner.log");
    let input_path = args.get(1).unwrap_or(default_input_path);
    let output_path = args.get(2).unwrap_or(default_output_path);
    let log_path = args.get(3).unwrap_or(default_log_path);

    // get line count and setup progress bar
    println!("Counting total...");
    let input_file = File::open(input_path).expect("Unexpected error opening input file");
    let mut log_file = File::create(log_path).expect("Unexpected error creating log file");

    let reader = BufReader::new(input_file);
    let lines = reader.lines();
    let line_count = lines.count().try_into().unwrap();

    // process file
    let input_file = File::open(input_path).expect("Unexpected error opening input file");
    let reader = BufReader::new(input_file);

    println!("Classifying...");
    let mut bar = ProgressBar::new(line_count);
    let lines: Vec<Line> = reader
        .lines()
        .enumerate()
        .map(|(idx, line)| classify_line(&mut log_file, &mut bar, idx, line.unwrap()))
        .collect();
    bar.finish();

    println!("Processing...");
    let bar = Arc::new(Mutex::new(ProgressBar::new(line_count)));
    let log_file = Arc::new(Mutex::new(log_file));
    let output_file = Arc::new(Mutex::new(
        File::create(output_path).expect("Unexpected error creating output file"),
    ));
    let futures = lines.into_iter().map(|line| {
        let bar = Arc::clone(&bar);
        let log_file = Arc::clone(&log_file);
        async move {
            let result = complete_title(log_file, line).await;
            let bar = bar.lock().await;
            bar.inc(1);
            result
        }
    });
    let results = futures::stream::iter(futures)
        .buffered(32)
        .then(|line| {
            let of = Arc::clone(&output_file);
            async move { write_line(of, line).await }
        })
        .collect::<Vec<()>>();
    results.await;
    bar.lock().await.finish();
    Ok(())
}
