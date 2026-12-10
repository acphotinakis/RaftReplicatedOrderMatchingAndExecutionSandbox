//! Generates benchmark and replay comparison figures from collected JSON and log artifacts.

use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use plotters::prelude::*;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct CiStats {
    median: f64,
    ci95_low: f64,
    ci95_high: f64,
}

#[derive(Debug, Deserialize)]
struct HistogramBucket {
    count: u64,
}

#[derive(Debug, Deserialize)]
struct BaselineReport {
    baseline: String,
    throughput_ci95: CiStats,
    intended_p99_ns_ci95: CiStats,
    raw_histogram_ns: Vec<HistogramBucket>,
}

struct ReplayPoint {
    label: String,
    mode: String,
    bars: u64,
    total_ops: u64,
    real_secs: f64,
}

fn parse_args() -> Result<(PathBuf, PathBuf, PathBuf), Box<dyn Error>> {
    let mut bench_dir = PathBuf::from("results/baseline_2026-12-09/benchmarks");
    let mut replay_dir = PathBuf::from("results/replay");
    let mut out_dir = PathBuf::from("results/figures");

    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--benchmarks" => {
                bench_dir = PathBuf::from(args.next().ok_or("missing --benchmarks value")?);
            }
            "--replay" => {
                replay_dir = PathBuf::from(args.next().ok_or("missing --replay value")?);
            }
            "--out" => {
                out_dir = PathBuf::from(args.next().ok_or("missing --out value")?);
            }
            "-h" | "--help" => {
                println!("Usage: generate-figures [--benchmarks DIR] [--replay DIR] [--out DIR]");
                std::process::exit(0);
            }
            other => return Err(format!("unknown argument: {other}").into()),
        }
    }
    Ok((bench_dir, replay_dir, out_dir))
}

fn load_baselines(bench_dir: &Path) -> Result<Vec<BaselineReport>, Box<dyn Error>> {
    let mut reports = Vec::new();
    for name in ["b1.json", "b2.json", "b3.json", "b4.json"] {
        let path = bench_dir.join(name);
        let text = fs::read_to_string(&path)?;
        reports.push(serde_json::from_str::<BaselineReport>(&text)?);
    }
    Ok(reports)
}

fn baseline_label(code: &str) -> &str {
    match code {
        "B1" => "Exec Only (B1)",
        "B2" => "Exec + WAL (B2)",
        "B3" => "Mem Raft (B3)",
        "B4" => "Durable Raft (B4)",
        other => other,
    }
}

fn draw_throughput_chart(
    reports: &[BaselineReport],
    out_path: &Path,
) -> Result<(), Box<dyn Error>> {
    let root = BitMapBackend::new(out_path, (1200, 640)).into_drawing_area();
    root.fill(&WHITE)?;

    let max_y = reports
        .iter()
        .map(|r| r.throughput_ci95.ci95_high)
        .fold(100.0_f64, f64::max)
        * 2.0;

    let mut chart = ChartBuilder::on(&root)
        .caption(
            "Controlled Baseline Throughput (Median with 95% CI, Log Scale)",
            ("sans-serif", 24).into_font(),
        )
        .margin(20)
        .x_label_area_size(55)
        .y_label_area_size(80)
        .build_cartesian_2d(0f64..4f64, (10f64..max_y).log_scale())?;

    chart
        .configure_mesh()
        .x_labels(9)
        .x_label_formatter(&|x| {
            let idx = x.floor() as usize;
            if (*x - (idx as f64 + 0.5)).abs() < 0.1 && idx < reports.len() {
                baseline_label(&reports[idx].baseline).to_string()
            } else {
                String::new()
            }
        })
        .y_desc("Throughput (ops/sec)")
        .x_desc("Execution / Consensus Configuration")
        .axis_desc_style(("sans-serif", 16))
        .label_style(("sans-serif", 13))
        .draw()?;

    let colors = [
        RGBColor(44, 123, 182),
        RGBColor(253, 174, 97),
        RGBColor(26, 150, 65),
        RGBColor(215, 25, 28),
    ];

    for (i, r) in reports.iter().enumerate() {
        let x0 = i as f64 + 0.2;
        let x1 = i as f64 + 0.8;
        let xm = i as f64 + 0.5;
        let color = colors[i % colors.len()];
        chart.draw_series(std::iter::once(Rectangle::new(
            [(x0, 10.0), (x1, r.throughput_ci95.median)],
            color.filled(),
        )))?;
        chart.draw_series(std::iter::once(PathElement::new(
            vec![
                (xm, r.throughput_ci95.ci95_low.max(10.0)),
                (xm, r.throughput_ci95.ci95_high),
            ],
            BLACK.stroke_width(2),
        )))?;
        chart.draw_series(std::iter::once(Text::new(
            format!("{:.1} ops/s", r.throughput_ci95.median),
            (xm - 0.18, r.throughput_ci95.ci95_high * 1.15),
            ("sans-serif", 13).into_font().color(&BLACK),
        )))?;
    }

    root.present()?;
    Ok(())
}

fn draw_p99_latency_chart(
    reports: &[BaselineReport],
    out_path: &Path,
) -> Result<(), Box<dyn Error>> {
    let root = BitMapBackend::new(out_path, (1200, 640)).into_drawing_area();
    root.fill(&WHITE)?;

    let to_us = |ns: f64| (ns / 1_000.0).max(0.5);
    let max_us = reports
        .iter()
        .map(|r| to_us(r.intended_p99_ns_ci95.ci95_high))
        .fold(1000.0_f64, f64::max)
        * 2.5;

    let mut chart = ChartBuilder::on(&root)
        .caption(
            "Controlled Baseline p99 Latency (Median with 95% CI, Log Scale)",
            ("sans-serif", 24).into_font(),
        )
        .margin(20)
        .x_label_area_size(55)
        .y_label_area_size(90)
        .build_cartesian_2d(0f64..4f64, (0.5f64..max_us).log_scale())?;

    chart
        .configure_mesh()
        .x_labels(9)
        .x_label_formatter(&|x| {
            let idx = x.floor() as usize;
            if (*x - (idx as f64 + 0.5)).abs() < 0.1 && idx < reports.len() {
                baseline_label(&reports[idx].baseline).to_string()
            } else {
                String::new()
            }
        })
        .y_desc("Intended p99 Latency (microseconds)")
        .x_desc("Execution / Consensus Configuration")
        .axis_desc_style(("sans-serif", 16))
        .label_style(("sans-serif", 13))
        .draw()?;

    let colors = [
        RGBColor(44, 123, 182),
        RGBColor(253, 174, 97),
        RGBColor(26, 150, 65),
        RGBColor(215, 25, 28),
    ];

    for (i, r) in reports.iter().enumerate() {
        let x0 = i as f64 + 0.2;
        let x1 = i as f64 + 0.8;
        let xm = i as f64 + 0.5;
        let med = to_us(r.intended_p99_ns_ci95.median);
        let lo = to_us(r.intended_p99_ns_ci95.ci95_low);
        let hi = to_us(r.intended_p99_ns_ci95.ci95_high);
        let color = colors[i % colors.len()];
        chart.draw_series(std::iter::once(Rectangle::new(
            [(x0, 0.5), (x1, med)],
            color.filled(),
        )))?;
        chart.draw_series(std::iter::once(PathElement::new(
            vec![(xm, lo), (xm, hi)],
            BLACK.stroke_width(2),
        )))?;
        let label = if med >= 1_000_000.0 {
            format!("{:.2} s", med / 1_000_000.0)
        } else if med >= 1_000.0 {
            format!("{:.2} ms", med / 1_000.0)
        } else {
            format!("{:.1} us", med)
        };
        chart.draw_series(std::iter::once(Text::new(
            label,
            (xm - 0.15, hi * 1.25),
            ("sans-serif", 13).into_font().color(&BLACK),
        )))?;
    }

    root.present()?;
    Ok(())
}

fn draw_histogram_chart(reports: &[BaselineReport], out_path: &Path) -> Result<(), Box<dyn Error>> {
    let root = BitMapBackend::new(out_path, (1050, 620)).into_drawing_area();
    root.fill(&WHITE)?;

    let bucket_labels = ["<=50ms", "<=100ms", "<=250ms", "<=1s", ">1s"];
    let max_count = reports
        .iter()
        .flat_map(|r| r.raw_histogram_ns.iter().map(|b| b.count))
        .max()
        .unwrap_or(500) as f64
        * 1.12;

    let mut chart = ChartBuilder::on(&root)
        .caption(
            "Sample Count by Latency Bucket Across Baselines (500 Ops Each)",
            ("sans-serif", 24).into_font(),
        )
        .margin(20)
        .x_label_area_size(55)
        .y_label_area_size(75)
        .build_cartesian_2d(0f64..5f64, 0f64..max_count)?;

    chart
        .configure_mesh()
        .x_labels(11)
        .x_label_formatter(&|x| {
            let idx = x.floor() as usize;
            if (*x - (idx as f64 + 0.5)).abs() < 0.1 && idx < bucket_labels.len() {
                bucket_labels[idx].to_string()
            } else {
                String::new()
            }
        })
        .y_desc("Operation Count (5 repeats x 100 ops)")
        .x_desc("Latency Bucket")
        .axis_desc_style(("sans-serif", 16))
        .label_style(("sans-serif", 13))
        .draw()?;

    let colors = [
        RGBColor(44, 123, 182),
        RGBColor(253, 174, 97),
        RGBColor(26, 150, 65),
        RGBColor(215, 25, 28),
    ];

    for (ri, r) in reports.iter().enumerate() {
        let color = colors[ri % colors.len()];
        let width = 0.18;
        let offset = 0.14 + (ri as f64) * width;
        chart
            .draw_series(r.raw_histogram_ns.iter().enumerate().map(|(bi, b)| {
                let x0 = bi as f64 + offset;
                let x1 = x0 + width * 0.9;
                Rectangle::new([(x0, 0.0), (x1, b.count as f64)], color.filled())
            }))?
            .label(baseline_label(&r.baseline))
            .legend(move |(x, y)| Rectangle::new([(x, y - 6), (x + 16, y + 6)], color.filled()));
    }

    chart
        .configure_series_labels()
        .position(SeriesLabelPosition::UpperMiddle)
        .background_style(WHITE.mix(0.85))
        .border_style(BLACK)
        .label_font(("sans-serif", 13))
        .draw()?;

    root.present()?;
    Ok(())
}

fn format_bars_short(bars: u64) -> String {
    if bars >= 1000 && bars.is_multiple_of(1000) {
        format!("{}k", bars / 1000)
    } else if bars >= 1000 && bars.is_multiple_of(500) {
        format!("{:.1}k", bars as f64 / 1000.0)
    } else {
        bars.to_string()
    }
}

fn parse_replay_logs(replay_dir: &Path) -> Result<Vec<ReplayPoint>, Box<dyn Error>> {
    let mut points = Vec::new();
    if !replay_dir.is_dir() {
        return Ok(points);
    }

    for entry in fs::read_dir(replay_dir)? {
        let path = entry?.path();
        if path.extension().and_then(|e| e.to_str()) != Some("log") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let (mode, mode_short, bars_str) = if let Some(b) = stem.strip_prefix("memory_only_bars") {
            ("memory-only", "Mem", b)
        } else if let Some(b) = stem.strip_prefix("durable_bars") {
            ("durable", "Dur", b)
        } else {
            continue;
        };
        let Ok(bars) = bars_str.parse::<u64>() else {
            continue;
        };

        let text = fs::read_to_string(&path)?;
        let mut events = 0u64;
        let mut orders = 0u64;
        let mut real_secs = 0.0_f64;
        for line in text.lines() {
            if line.contains("Replay complete:") {
                for part in line.split([',', ' ']) {
                    if let Some(v) = part.strip_prefix("market_events_applied=") {
                        events = v.parse().unwrap_or(0);
                    } else if let Some(v) = part.strip_prefix("orders_applied=") {
                        orders = v.parse().unwrap_or(0);
                    }
                }
            } else if let Some(v) = line.strip_prefix("real ") {
                real_secs = v.trim().parse().unwrap_or(0.0);
            }
        }
        if events == 0 {
            continue;
        }
        points.push(ReplayPoint {
            label: format!("{mode_short} {}", format_bars_short(bars)),
            mode: mode.to_string(),
            bars,
            total_ops: 1 + events + orders,
            real_secs,
        });
    }

    points.sort_by_key(|p| (if p.mode == "memory-only" { 0 } else { 1 }, p.bars));
    Ok(points)
}

fn draw_replay_chart(points: &[ReplayPoint], out_path: &Path) -> Result<(), Box<dyn Error>> {
    if points.is_empty() {
        return Ok(());
    }
    let root = BitMapBackend::new(out_path, (1200, 640)).into_drawing_area();
    root.fill(&WHITE)?;

    let max_secs = points.iter().map(|p| p.real_secs).fold(10.0_f64, f64::max) * 1.18;

    let mut by_mode: BTreeMap<&str, Vec<&ReplayPoint>> = BTreeMap::new();
    for p in points {
        by_mode.entry(p.mode.as_str()).or_default().push(p);
    }

    let mut chart = ChartBuilder::on(&root)
        .caption(
            "Lockstep Market Replay Wall-Clock Scaling (Up to Full 10,000-Bar Dataset)",
            ("sans-serif", 24).into_font(),
        )
        .margin(20)
        .x_label_area_size(55)
        .y_label_area_size(75)
        .build_cartesian_2d(0f64..(points.len() as f64), 0f64..max_secs)?;

    chart
        .configure_mesh()
        .x_labels(points.len() * 2 + 1)
        .x_label_formatter(&|x| {
            let idx = x.floor() as usize;
            if (*x - (idx as f64 + 0.5)).abs() < 0.1 && idx < points.len() {
                points[idx].label.clone()
            } else {
                String::new()
            }
        })
        .y_desc("Wall-Clock Runtime (seconds)")
        .x_desc("Replay Configuration")
        .axis_desc_style(("sans-serif", 16))
        .label_style(("sans-serif", 13))
        .draw()?;

    for (i, p) in points.iter().enumerate() {
        let color = if p.mode == "durable" {
            RGBColor(215, 25, 28)
        } else {
            RGBColor(26, 150, 65)
        };
        let x0 = i as f64 + 0.2;
        let x1 = i as f64 + 0.8;
        let xm = i as f64 + 0.5;
        chart.draw_series(std::iter::once(Rectangle::new(
            [(x0, 0.0), (x1, p.real_secs)],
            color.filled(),
        )))?;
        let ops_per_sec = if p.real_secs > 0.0 {
            p.total_ops as f64 / p.real_secs
        } else {
            0.0
        };
        chart.draw_series(std::iter::once(Text::new(
            format!("{:.2}s ({:.1} ops/s)", p.real_secs, ops_per_sec),
            (xm - 0.25, p.real_secs + max_secs * 0.025),
            ("sans-serif", 13).into_font().color(&BLACK),
        )))?;
    }

    root.present()?;
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let (bench_dir, replay_dir, out_dir) = parse_args()?;
    fs::create_dir_all(&out_dir)?;

    let reports = load_baselines(&bench_dir)?;
    draw_throughput_chart(&reports, &out_dir.join("benchmark_throughput.png"))?;
    draw_p99_latency_chart(&reports, &out_dir.join("benchmark_p99_latency.png"))?;
    draw_histogram_chart(&reports, &out_dir.join("benchmark_latency_histogram.png"))?;

    let replay_points = parse_replay_logs(&replay_dir)?;
    draw_replay_chart(&replay_points, &out_dir.join("replay_scaling.png"))?;

    println!(
        "Generated benchmark and replay figures in {}",
        out_dir.display()
    );
    Ok(())
}
