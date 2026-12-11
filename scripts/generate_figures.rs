//! Generates benchmark and replay comparison figures from collected JSON and log artifacts.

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
    le_ns: u64,
    count: u64,
}

#[derive(Debug, Deserialize)]
struct RepeatSample {
    throughput_ops_per_sec: f64,
    target_rate_ops_per_sec: u64,
    is_saturated: bool,
    intended_p99_ns: u64,
    service_p99_ns: u64,
}

#[derive(Debug, Deserialize)]
struct BaselineReport {
    baseline: String,
    throughput_ci95: CiStats,
    intended_p99_ns_ci95: CiStats,
    raw_histogram_ns: Vec<HistogramBucket>,
    repeats: Vec<RepeatSample>,
}

struct ReplayPoint {
    mode: String,
    bars: u64,
    total_ops: u64,
    real_secs: f64,
}

fn parse_args() -> Result<(PathBuf, PathBuf, PathBuf), Box<dyn Error>> {
    let mut bench_dir = PathBuf::from("results/baseline_2026-12-10/benchmarks");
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

fn median_f64(mut vals: Vec<f64>) -> f64 {
    if vals.is_empty() {
        return 0.0;
    }
    vals.sort_by(|a, b| a.total_cmp(b));
    let mid = vals.len() / 2;
    if vals.len().is_multiple_of(2) {
        (vals[mid - 1] + vals[mid]) / 2.0
    } else {
        vals[mid]
    }
}

fn draw_throughput_chart(
    reports: &[BaselineReport],
    out_path: &Path,
) -> Result<(), Box<dyn Error>> {
    let root = BitMapBackend::new(out_path, (2600, 1600)).into_drawing_area();
    root.fill(&WHITE)?;

    let max_y = reports
        .iter()
        .map(|r| r.throughput_ci95.ci95_high)
        .fold(100.0_f64, f64::max)
        * 2.4;

    let mut chart = ChartBuilder::on(&root)
        .caption(
            "Controlled Baseline Throughput (Median, 95% CI, and 5 Repeats)",
            ("sans-serif", 52).into_font(),
        )
        .margin(45)
        .x_label_area_size(120)
        .y_label_area_size(180)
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
        .y_desc("Throughput (ops/sec, log scale)")
        .x_desc("Configuration (with Offered Target Rate)")
        .axis_desc_style(("sans-serif", 36))
        .label_style(("sans-serif", 30))
        .draw()?;

    let colors = [
        RGBColor(44, 123, 182),
        RGBColor(253, 174, 97),
        RGBColor(26, 150, 65),
        RGBColor(215, 25, 28),
    ];

    for (i, r) in reports.iter().enumerate() {
        let x0 = i as f64 + 0.22;
        let x1 = i as f64 + 0.78;
        let xm = i as f64 + 0.5;
        let color = colors[i % colors.len()];
        chart.draw_series(std::iter::once(Rectangle::new(
            [(x0, 10.0), (x1, r.throughput_ci95.median)],
            color.mix(0.8).filled(),
        )))?;
        chart.draw_series(std::iter::once(PathElement::new(
            vec![
                (xm, r.throughput_ci95.ci95_low.max(10.0)),
                (xm, r.throughput_ci95.ci95_high),
            ],
            BLACK.stroke_width(4),
        )))?;

        // Plot individual repeat points with slight horizontal jitter
        let n = r.repeats.len().max(1);
        for (ri, rep) in r.repeats.iter().enumerate() {
            let offset = if n > 1 {
                -0.14 + 0.28 * (ri as f64 / (n - 1) as f64)
            } else {
                0.0
            };
            chart.draw_series(std::iter::once(Circle::new(
                (xm + offset, rep.throughput_ops_per_sec.max(10.0)),
                9,
                BLACK.filled(),
            )))?;
        }

        let target = r
            .repeats
            .first()
            .map(|rep| rep.target_rate_ops_per_sec)
            .unwrap_or(0);
        let any_sat = r.repeats.iter().any(|rep| rep.is_saturated);
        let label = if any_sat {
            format!(
                "{:.1} ops/s (tgt {}, SAT)",
                r.throughput_ci95.median, target
            )
        } else {
            format!("{:.1} ops/s (tgt {})", r.throughput_ci95.median, target)
        };
        chart.draw_series(std::iter::once(Text::new(
            label,
            (xm - 0.32, r.throughput_ci95.ci95_high * 1.22),
            ("sans-serif", 28).into_font().color(&BLACK),
        )))?;
    }

    root.present()?;
    Ok(())
}

fn format_us(us: f64) -> String {
    if us >= 1_000_000.0 {
        format!("{:.2}s", us / 1_000_000.0)
    } else if us >= 1_000.0 {
        format!("{:.1}ms", us / 1_000.0)
    } else {
        format!("{:.1}us", us)
    }
}

fn draw_p99_latency_chart(
    reports: &[BaselineReport],
    out_path: &Path,
) -> Result<(), Box<dyn Error>> {
    let root = BitMapBackend::new(out_path, (2600, 1600)).into_drawing_area();
    root.fill(&WHITE)?;

    let to_us = |ns: f64| (ns / 1_000.0).max(0.5);
    let max_us = reports
        .iter()
        .map(|r| to_us(r.intended_p99_ns_ci95.ci95_high))
        .fold(1000.0_f64, f64::max)
        * 3.2;

    let mut chart = ChartBuilder::on(&root)
        .caption(
            "p99 Latency: Intended Schedule vs. Service Time (Log Scale, 5 Repeats)",
            ("sans-serif", 50).into_font(),
        )
        .margin(45)
        .x_label_area_size(120)
        .y_label_area_size(200)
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
        .y_desc("p99 Latency (microseconds, log scale)")
        .x_desc("Configuration")
        .axis_desc_style(("sans-serif", 36))
        .label_style(("sans-serif", 30))
        .draw()?;

    let intended_color = RGBColor(44, 123, 182);
    let service_color = RGBColor(230, 97, 1);

    for (i, r) in reports.iter().enumerate() {
        let base = i as f64;
        // Left bar: Intended p99
        let ix0 = base + 0.14;
        let ix1 = base + 0.46;
        let ixm = (ix0 + ix1) / 2.0;
        let imed = to_us(r.intended_p99_ns_ci95.median);
        let ilo = to_us(r.intended_p99_ns_ci95.ci95_low);
        let ihi = to_us(r.intended_p99_ns_ci95.ci95_high);

        let series = chart.draw_series(std::iter::once(Rectangle::new(
            [(ix0, 0.5), (ix1, imed)],
            intended_color.mix(0.85).filled(),
        )))?;
        if i == 0 {
            series
                .label("Intended p99 (t_ack - t_scheduled)")
                .legend(move |(x, y)| {
                    Rectangle::new([(x, y - 12), (x + 32, y + 12)], intended_color.filled())
                });
        }
        chart.draw_series(std::iter::once(PathElement::new(
            vec![(ixm, ilo), (ixm, ihi)],
            BLACK.stroke_width(4),
        )))?;
        for (ri, rep) in r.repeats.iter().enumerate() {
            let off = -0.06 + 0.12 * (ri as f64 / (r.repeats.len().max(1) - 1).max(1) as f64);
            chart.draw_series(std::iter::once(Circle::new(
                (ixm + off, to_us(rep.intended_p99_ns as f64)),
                7,
                BLACK.filled(),
            )))?;
        }
        chart.draw_series(std::iter::once(Text::new(
            format_us(imed),
            (ix0, ihi * 1.25),
            ("sans-serif", 26).into_font().color(&BLACK),
        )))?;

        // Right bar: Service p99
        let sx0 = base + 0.54;
        let sx1 = base + 0.86;
        let sxm = (sx0 + sx1) / 2.0;
        let service_vals: Vec<f64> = r
            .repeats
            .iter()
            .map(|rep| to_us(rep.service_p99_ns as f64))
            .collect();
        let smed = median_f64(service_vals.clone());
        let shi = service_vals.iter().copied().fold(smed, f64::max);

        let s_series = chart.draw_series(std::iter::once(Rectangle::new(
            [(sx0, 0.5), (sx1, smed)],
            service_color.mix(0.85).filled(),
        )))?;
        if i == 0 {
            s_series
                .label("Service p99 (t_ack - t_send)")
                .legend(move |(x, y)| {
                    Rectangle::new([(x, y - 12), (x + 32, y + 12)], service_color.filled())
                });
        }
        for (ri, &sv) in service_vals.iter().enumerate() {
            let off = -0.06 + 0.12 * (ri as f64 / (service_vals.len().max(1) - 1).max(1) as f64);
            chart.draw_series(std::iter::once(Circle::new(
                (sxm + off, sv),
                7,
                BLACK.filled(),
            )))?;
        }
        chart.draw_series(std::iter::once(Text::new(
            format_us(smed),
            (sx0, shi * 1.25),
            ("sans-serif", 26).into_font().color(&BLACK),
        )))?;
    }

    chart
        .configure_series_labels()
        .position(SeriesLabelPosition::UpperLeft)
        .background_style(WHITE.mix(0.88))
        .border_style(BLACK)
        .label_font(("sans-serif", 30))
        .draw()?;

    root.present()?;
    Ok(())
}

fn draw_ecdf_chart(reports: &[BaselineReport], out_path: &Path) -> Result<(), Box<dyn Error>> {
    let root = BitMapBackend::new(out_path, (2600, 1550)).into_drawing_area();
    root.fill(&WHITE)?;

    let mut chart = ChartBuilder::on(&root)
        .caption(
            "Empirical Latency CDF Using Recorded Bucket Boundaries (Log Time Scale)",
            ("sans-serif", 50).into_font(),
        )
        .margin(45)
        .x_label_area_size(120)
        .y_label_area_size(170)
        .build_cartesian_2d((0.2f64..5_000_000.0f64).log_scale(), 0f64..1.05f64)?;

    chart
        .configure_mesh()
        .y_desc("Cumulative Fraction of Operations")
        .x_desc("Latency Upper Bound (microseconds, log scale)")
        .axis_desc_style(("sans-serif", 36))
        .label_style(("sans-serif", 30))
        .draw()?;

    let colors = [
        RGBColor(44, 123, 182),
        RGBColor(253, 174, 97),
        RGBColor(26, 150, 65),
        RGBColor(215, 25, 28),
    ];

    for (ri, r) in reports.iter().enumerate() {
        let color = colors[ri % colors.len()];
        let total: u64 = r.raw_histogram_ns.iter().map(|b| b.count).sum();
        if total == 0 {
            continue;
        }
        let mut pts = Vec::new();
        let mut cum = 0u64;
        for b in &r.raw_histogram_ns {
            cum += b.count;
            let x_us = if b.le_ns == u64::MAX {
                3_000_000.0 // >1s overflow bucket plotted at 3s right edge
            } else {
                (b.le_ns as f64 / 1_000.0).max(0.25)
            };
            let frac = cum as f64 / total as f64;
            pts.push((x_us, frac));
        }

        chart
            .draw_series(LineSeries::new(pts.clone(), color.stroke_width(6)))?
            .label(baseline_label(&r.baseline))
            .legend(move |(x, y)| {
                PathElement::new(vec![(x, y), (x + 36, y)], color.stroke_width(6))
            });
        chart.draw_series(pts.into_iter().map(|p| Circle::new(p, 9, color.filled())))?;
    }

    chart
        .configure_series_labels()
        .position(SeriesLabelPosition::LowerRight)
        .background_style(WHITE.mix(0.88))
        .border_style(BLACK)
        .label_font(("sans-serif", 30))
        .draw()?;

    root.present()?;
    Ok(())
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
        let (mode, bars_str) = if let Some(b) = stem.strip_prefix("memory_only_bars") {
            ("memory-only", b)
        } else if let Some(b) = stem.strip_prefix("durable_bars") {
            ("durable", b)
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
    let root = BitMapBackend::new(out_path, (3200, 1440)).into_drawing_area();
    root.fill(&WHITE)?;
    let (left, right) = root.split_horizontally(1600);

    let max_bars = points.iter().map(|p| p.bars as f64).fold(1000.0, f64::max) * 1.08;
    let max_secs = points.iter().map(|p| p.real_secs).fold(10.0, f64::max) * 1.15;
    let max_ops = points
        .iter()
        .map(|p| {
            if p.real_secs > 0.0 {
                p.total_ops as f64 / p.real_secs
            } else {
                0.0
            }
        })
        .fold(100.0, f64::max)
        * 1.4;

    let mem_color = RGBColor(26, 150, 65);
    let dur_color = RGBColor(215, 25, 28);

    // Left panel: Elapsed Runtime vs Bars
    let mut c_left = ChartBuilder::on(&left)
        .caption(
            "Lockstep Replay Elapsed Time (Single Run / Point)",
            ("sans-serif", 44).into_font(),
        )
        .margin(40)
        .x_label_area_size(110)
        .y_label_area_size(160)
        .build_cartesian_2d(0f64..max_bars, 0f64..max_secs)?;

    c_left
        .configure_mesh()
        .x_desc("Market Bars Replayed")
        .y_desc("Elapsed Wall-Clock Time (seconds)")
        .axis_desc_style(("sans-serif", 32))
        .label_style(("sans-serif", 28))
        .draw()?;

    for (mode, label, color) in [
        ("memory-only", "Memory-Only Raft", mem_color),
        ("durable", "Durable Raft (F_FULLFSYNC)", dur_color),
    ] {
        let pts: Vec<(f64, f64)> = points
            .iter()
            .filter(|p| p.mode == mode)
            .map(|p| (p.bars as f64, p.real_secs))
            .collect();
        c_left
            .draw_series(LineSeries::new(pts.clone(), color.stroke_width(6)))?
            .label(label)
            .legend(move |(x, y)| {
                PathElement::new(vec![(x, y), (x + 36, y)], color.stroke_width(6))
            });
        c_left.draw_series(pts.into_iter().map(|p| Circle::new(p, 10, color.filled())))?;
    }

    c_left
        .configure_series_labels()
        .position(SeriesLabelPosition::UpperLeft)
        .background_style(WHITE.mix(0.88))
        .border_style(BLACK)
        .label_font(("sans-serif", 28))
        .draw()?;

    // Right panel: Effective Throughput (ops/s, log scale) vs Bars
    let mut c_right = ChartBuilder::on(&right)
        .caption(
            "Effective Replay Throughput (Log Scale)",
            ("sans-serif", 44).into_font(),
        )
        .margin(40)
        .x_label_area_size(110)
        .y_label_area_size(170)
        .build_cartesian_2d(0f64..max_bars, (10f64..max_ops).log_scale())?;

    c_right
        .configure_mesh()
        .x_desc("Market Bars Replayed")
        .y_desc("Effective Throughput (ops/sec)")
        .axis_desc_style(("sans-serif", 32))
        .label_style(("sans-serif", 28))
        .draw()?;

    for (mode, label, color) in [
        ("memory-only", "Memory-Only Raft", mem_color),
        ("durable", "Durable Raft (F_FULLFSYNC)", dur_color),
    ] {
        let pts: Vec<(f64, f64)> = points
            .iter()
            .filter(|p| p.mode == mode && p.real_secs > 0.0)
            .map(|p| (p.bars as f64, p.total_ops as f64 / p.real_secs))
            .collect();
        c_right
            .draw_series(LineSeries::new(pts.clone(), color.stroke_width(6)))?
            .label(label)
            .legend(move |(x, y)| {
                PathElement::new(vec![(x, y), (x + 36, y)], color.stroke_width(6))
            });
        c_right.draw_series(pts.into_iter().map(|p| Circle::new(p, 10, color.filled())))?;
    }

    c_right
        .configure_series_labels()
        .position(SeriesLabelPosition::UpperRight)
        .background_style(WHITE.mix(0.88))
        .border_style(BLACK)
        .label_font(("sans-serif", 28))
        .draw()?;

    root.present()?;
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let (bench_dir, replay_dir, out_dir) = parse_args()?;
    fs::create_dir_all(&out_dir)?;

    let reports = load_baselines(&bench_dir)?;
    draw_throughput_chart(&reports, &out_dir.join("benchmark_throughput.png"))?;
    draw_p99_latency_chart(&reports, &out_dir.join("benchmark_p99_latency.png"))?;
    draw_ecdf_chart(&reports, &out_dir.join("benchmark_latency_histogram.png"))?;

    let replay_points = parse_replay_logs(&replay_dir)?;
    draw_replay_chart(&replay_points, &out_dir.join("replay_scaling.png"))?;

    println!(
        "Generated benchmark and replay figures in {}",
        out_dir.display()
    );
    Ok(())
}
