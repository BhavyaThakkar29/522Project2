//! Benchmark: red-black tree against AVL tree (ECE 522, Project 2, Part 3).
//!
//! For every tree size in 10,000 / 40,000 / 70,000 / 100,000 / 130,000 and
//! for each of the two trees:
//!
//!   1. start with an empty tree
//!   2. insert `size` keys in increasing order (1, 2, 3, ...)   <- timed
//!   3. search for the `size / 10` lowest keys                  <- timed
//!
//! Inserting and searching are timed separately. Increasing keys are the
//! worst case for a plain binary search tree, and the lowest keys sit at the
//! very bottom of the tree, which is the worst case for searching.
//!
//! Every case is repeated several times and the median is reported, because
//! a single run can be thrown off by whatever else the computer is doing.
//!
//! Run it with:   cargo run --release --bin benchmark [RUNS]
//! (always `--release`: the unoptimized debug build gives misleading times)
//!
//! It writes these files into the folder `benchmark_results`:
//!   results_raw.csv      every single run
//!   results_summary.csv  the medians used in the charts
//!   insert_time.png      chart: insert time against tree size
//!   search_time.png      chart: search time against tree size

use plotters::prelude::*;
use std::env;
use std::error::Error;
use std::fs;
use std::hint::black_box;
use std::path::Path;
use std::process;
use std::time::Instant;
use trees::{AvlTree, RedBlackTree, SearchTree};

/// The tree sizes from the assignment.
const SIZES: [u32; 5] = [10_000, 40_000, 70_000, 100_000, 130_000];

/// How many times each case is repeated unless you give a number.
const DEFAULT_RUNS: usize = 10;

const OUTPUT_DIR: &str = "benchmark_results";

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Avl,
    RedBlack,
}

const KINDS: [Kind; 2] = [Kind::Avl, Kind::RedBlack];

impl Kind {
    fn label(self) -> &'static str {
        match self {
            Kind::Avl => "AVL",
            Kind::RedBlack => "Red-black",
        }
    }

    /// Chart color. These are the first two colors of a palette checked to be
    /// easy to tell apart, including for color-blind readers.
    fn color(self) -> RGBColor {
        match self {
            Kind::Avl => RGBColor(0x25, 0x7d, 0xe0),
            Kind::RedBlack => RGBColor(0xf4, 0x72, 0x30),
        }
    }
}

/// The result of one run on one tree.
struct Sample {
    insert_ms: f64,
    search_ms: f64,
    height: usize,
}

struct Record {
    kind: Kind,
    size: u32,
    run: usize,
    sample: Sample,
}

/// The median of each case, which is what the charts show.
struct Summary {
    kind: Kind,
    size: u32,
    searched: u32,
    insert_ms: f64,
    search_ms: f64,
    height: usize,
}

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e}");
        process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let runs = runs_from_args()?;
    fs::create_dir_all(OUTPUT_DIR)
        .map_err(|e| format!("cannot create the folder `{OUTPUT_DIR}`: {e}"))?;

    println!("Benchmark: AVL tree against red-black tree");
    println!("Sizes: {SIZES:?}, each repeated {runs} times (median reported)");

    // One untimed run of each tree first, so the very first measurement is
    // not slowed down by the computer "waking up".
    for kind in KINDS {
        measure_kind(kind, SIZES[0])?;
    }

    // The two trees take turns inside every round, so if the computer gets
    // busy for a moment it affects both trees about equally.
    let mut records = Vec::new();
    for &size in &SIZES {
        for run in 1..=runs {
            for kind in KINDS {
                let sample = measure_kind(kind, size)?;
                records.push(Record { kind, size, run, sample });
            }
        }
        println!("  size {size}: done");
    }

    let summary = summarize(&records);
    print_table(&summary, runs);

    save_csv_files(&records, &summary)?;
    draw_chart(
        &Path::new(OUTPUT_DIR).join("insert_time.png"),
        "Insert time (keys inserted in increasing order)",
        &series(&summary, |s| s.insert_ms),
        runs,
    )?;
    draw_chart(
        &Path::new(OUTPUT_DIR).join("search_time.png"),
        "Search time (the lowest 10% of the keys)",
        &series(&summary, |s| s.search_ms),
        runs,
    )?;

    println!("\nSaved to the folder `{OUTPUT_DIR}`:");
    println!("  results_raw.csv, results_summary.csv, insert_time.png, search_time.png");
    Ok(())
}

/// Optional first argument: how many times to repeat each case.
fn runs_from_args() -> Result<usize, Box<dyn Error>> {
    match env::args().nth(1) {
        None => Ok(DEFAULT_RUNS),
        Some(text) => match text.parse::<usize>() {
            Ok(n) if n >= 1 => Ok(n),
            _ => Err(format!("RUNS must be a whole number of at least 1, got `{text}`").into()),
        },
    }
}

// ------------------------------------------------------------ measuring

fn measure_kind(kind: Kind, size: u32) -> Result<Sample, Box<dyn Error>> {
    match kind {
        Kind::Avl => measure(AvlTree::<u32>::new(), size),
        Kind::RedBlack => measure(RedBlackTree::<u32>::new(), size),
    }
}

/// Run the test from the assignment on one empty tree: time the inserts,
/// then time the searches. Works for any tree, so both are measured by
/// exactly the same code.
fn measure<Tree: SearchTree<u32>>(mut tree: Tree, size: u32) -> Result<Sample, Box<dyn Error>> {
    let start = Instant::now();
    for key in 1..=size {
        black_box(tree.insert(key)); // black_box stops the compiler skipping the work
    }
    let insert_ms = start.elapsed().as_secs_f64() * 1000.0;

    let searched = size / 10;
    let mut found = 0;
    let start = Instant::now();
    for key in 1..=searched {
        if black_box(tree.contains(&key)) {
            found += 1;
        }
    }
    let search_ms = start.elapsed().as_secs_f64() * 1000.0;

    // Outside the timers: make sure the tree really holds what we put in.
    if found != searched {
        return Err(format!("only {found} of the {searched} keys were found").into());
    }
    Ok(Sample {
        insert_ms,
        search_ms,
        height: tree.height(),
    })
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(|a, b| a.total_cmp(b));
    let middle = values.len() / 2;
    if values.len() % 2 == 1 {
        values[middle]
    } else {
        (values[middle - 1] + values[middle]) / 2.0
    }
}

fn summarize(records: &[Record]) -> Vec<Summary> {
    let mut summary = Vec::new();
    for kind in KINDS {
        for &size in &SIZES {
            let mine: Vec<&Record> = records
                .iter()
                .filter(|r| r.kind == kind && r.size == size)
                .collect();
            summary.push(Summary {
                kind,
                size,
                searched: size / 10,
                insert_ms: median(mine.iter().map(|r| r.sample.insert_ms).collect()),
                search_ms: median(mine.iter().map(|r| r.sample.search_ms).collect()),
                height: mine[0].sample.height,
            });
        }
    }
    summary
}

// -------------------------------------------------------------- output

fn print_table(summary: &[Summary], runs: usize) {
    println!("\nMedian of {runs} runs (milliseconds)\n");
    println!(
        "{:<10} {:>8} {:>10} {:>14} {:>14} {:>8}",
        "Tree", "Size", "Searched", "Insert (ms)", "Search (ms)", "Height"
    );
    for s in summary {
        println!(
            "{:<10} {:>8} {:>10} {:>14.3} {:>14.3} {:>8}",
            s.kind.label(),
            s.size,
            s.searched,
            s.insert_ms,
            s.search_ms,
            s.height
        );
    }
}

fn save_csv_files(records: &[Record], summary: &[Summary]) -> Result<(), Box<dyn Error>> {
    let mut raw = String::from("tree,size,run,insert_ms,search_ms,height\n");
    for r in records {
        raw += &format!(
            "{},{},{},{:.4},{:.4},{}\n",
            r.kind.label(),
            r.size,
            r.run,
            r.sample.insert_ms,
            r.sample.search_ms,
            r.sample.height
        );
    }
    fs::write(Path::new(OUTPUT_DIR).join("results_raw.csv"), raw)?;

    let mut table = String::from("tree,size,keys_searched,insert_ms_median,search_ms_median,height\n");
    for s in summary {
        table += &format!(
            "{},{},{},{:.4},{:.4},{}\n",
            s.kind.label(),
            s.size,
            s.searched,
            s.insert_ms,
            s.search_ms,
            s.height
        );
    }
    fs::write(Path::new(OUTPUT_DIR).join("results_summary.csv"), table)?;
    Ok(())
}

// --------------------------------------------------------------- charts

/// One line on a chart: a tree's (size, time) points.
struct Line {
    label: &'static str,
    color: RGBColor,
    points: Vec<(f64, f64)>,
}

/// Pick one measurement out of the summary for each tree.
fn series(summary: &[Summary], value: impl Fn(&Summary) -> f64) -> Vec<Line> {
    KINDS
        .iter()
        .map(|&kind| Line {
            label: kind.label(),
            color: kind.color(),
            points: summary
                .iter()
                .filter(|s| s.kind == kind)
                .map(|s| (s.size as f64, value(s)))
                .collect(),
        })
        .collect()
}

/// Draw a line chart (tree size across, time up) and save it as a PNG.
fn draw_chart(path: &Path, title: &str, lines: &[Line], runs: usize) -> Result<(), Box<dyn Error>> {
    const TEXT: RGBColor = RGBColor(0x19, 0x19, 0x19);
    const TEXT_LIGHT: RGBColor = RGBColor(0x66, 0x66, 0x66);

    let largest_size = SIZES[SIZES.len() - 1] as f64;
    let slowest = lines
        .iter()
        .flat_map(|l| l.points.iter().map(|p| p.1))
        .fold(0.0_f64, f64::max);

    let root = BitMapBackend::new(path, (1000, 600)).into_drawing_area();
    root.fill(&WHITE)?;

    let mut chart = ChartBuilder::on(&root)
        .caption(title, ("sans-serif", 26).into_font().color(&TEXT))
        .margin(20)
        .x_label_area_size(55)
        .y_label_area_size(80)
        // The time axis starts at 0 and the size axis leaves room on the
        // right for the labels at the end of each line.
        .build_cartesian_2d(0.0..largest_size * 1.22, 0.0..slowest * 1.15)?;

    chart
        .configure_mesh()
        .x_desc("Tree size (number of keys)")
        .y_desc(format!("Time in milliseconds (median of {runs} runs)"))
        .axis_desc_style(("sans-serif", 18).into_font().color(&TEXT))
        .label_style(("sans-serif", 15).into_font().color(&TEXT_LIGHT))
        .x_labels(8)
        .y_labels(8)
        .x_label_formatter(&|x| format!("{}k", (*x / 1000.0).round() as i64))
        .y_label_formatter(&|y| format!("{y:.1}"))
        .light_line_style(WHITE.mix(0.0))
        .bold_line_style(RGBColor(0xe4, 0xe4, 0xe4))
        .axis_style(RGBColor(0xb0, 0xb0, 0xb0))
        .draw()?;

    // The line whose last point is higher puts its label above the point and
    // the other one below it, so the two labels never sit on top of each other.
    let last_value = |l: &Line| l.points.last().map_or(0.0, |p| p.1);
    let highest = lines
        .iter()
        .map(last_value)
        .fold(f64::NEG_INFINITY, f64::max);

    for line in lines {
        let color = line.color;
        chart
            .draw_series(LineSeries::new(line.points.clone(), color.stroke_width(3)))?
            .label(line.label)
            .legend(move |(x, y)| PathElement::new(vec![(x, y), (x + 24, y)], color.stroke_width(3)));

        // A dot on every measured size, with a white ring so dots stay
        // readable where the two lines come close.
        chart.draw_series(
            line.points
                .iter()
                .map(|&p| Circle::new(p, 7, WHITE.filled())),
        )?;
        chart.draw_series(
            line.points
                .iter()
                .map(|&p| Circle::new(p, 5, color.filled())),
        )?;

        // Label only the end of the line.
        if let Some(&(x, y)) = line.points.last() {
            let above = last_value(line) >= highest;
            let offset_y = if above { -24 } else { 8 };
            chart.draw_series(std::iter::once(
                EmptyElement::at((x, y))
                    + Text::new(
                        format!("{}: {:.2} ms", line.label, y),
                        (14, offset_y),
                        ("sans-serif", 16).into_font().color(&TEXT),
                    ),
            ))?;
        }
    }

    chart
        .configure_series_labels()
        .position(SeriesLabelPosition::UpperLeft)
        .background_style(WHITE.mix(0.85))
        .border_style(RGBColor(0xb0, 0xb0, 0xb0))
        .label_font(("sans-serif", 16).into_font().color(&TEXT))
        .draw()?;

    root.present()?;
    Ok(())
}
