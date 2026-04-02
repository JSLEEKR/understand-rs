use std::path::PathBuf;
use std::time::Instant;

use anyhow::Result;
use clap::{Parser, Subcommand};
use colored::Colorize;

use understand_rs::export::{self, ExportFormat};
use understand_rs::graph::CodeGraph;
use understand_rs::query::{self, Query};

#[derive(Parser)]
#[command(
    name = "understand-rs",
    version,
    about = "Turn any codebase into a searchable knowledge graph",
    long_about = "understand-rs analyzes source code using tree-sitter, builds a knowledge graph,\nand lets you search, query, and export relationships between code elements."
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Analyze a directory and build a knowledge graph
    Analyze {
        /// Path to the directory to analyze
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Export format: json, dot, mermaid, csv
        #[arg(short, long, default_value = "json")]
        format: String,

        /// Output file path (prints to stdout if not specified)
        #[arg(short, long)]
        output: Option<PathBuf>,

        /// Show statistics only
        #[arg(short, long)]
        stats: bool,
    },

    /// Query the knowledge graph
    Query {
        /// The query to execute (e.g., "Config", "callers:foo", "kind:struct")
        query: String,

        /// Path to the directory to analyze
        #[arg(short, long, default_value = ".")]
        path: PathBuf,

        /// Maximum number of results
        #[arg(short = 'n', long, default_value = "20")]
        limit: usize,
    },

    /// Show statistics about the codebase
    Stats {
        /// Path to the directory to analyze
        #[arg(default_value = ".")]
        path: PathBuf,
    },

    /// Export a previously analyzed graph
    Export {
        /// Path to the directory to analyze
        #[arg(default_value = ".")]
        path: PathBuf,

        /// Export format: json, dot, mermaid, csv
        #[arg(short, long, default_value = "json")]
        format: String,

        /// Output file path (prints to stdout if not specified)
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Analyze {
            path,
            format,
            output,
            stats,
        } => cmd_analyze(&path, &format, output.as_deref(), stats),
        Commands::Query { query, path, limit } => cmd_query(&path, &query, limit),
        Commands::Stats { path } => cmd_stats(&path),
        Commands::Export {
            path,
            format,
            output,
        } => cmd_export(&path, &format, output.as_deref()),
    }
}

fn cmd_analyze(
    path: &PathBuf,
    format: &str,
    output: Option<&std::path::Path>,
    stats_only: bool,
) -> Result<()> {
    eprintln!("{} Analyzing {}...", "=>".green().bold(), path.display());
    let start = Instant::now();

    let graph = CodeGraph::analyze(path)?;
    let elapsed = start.elapsed();

    eprintln!(
        "{} Analysis complete in {:.2}s ({} nodes, {} edges)",
        "=>".green().bold(),
        elapsed.as_secs_f64(),
        graph.node_count(),
        graph.edge_count(),
    );

    if stats_only {
        print_stats(&graph);
        return Ok(());
    }

    let fmt = ExportFormat::from_str(format)
        .ok_or_else(|| anyhow::anyhow!("Unknown format: {}. Use json, dot, mermaid, or csv", format))?;

    if let Some(out_path) = output {
        export::export_to_file(&graph, fmt, out_path)?;
        eprintln!("{} Exported to {}", "=>".green().bold(), out_path.display());
    } else {
        let content = export::export_to_string(&graph, fmt)?;
        println!("{}", content);
    }

    Ok(())
}

fn cmd_query(path: &PathBuf, query_str: &str, limit: usize) -> Result<()> {
    let graph = CodeGraph::analyze(path)?;
    let query = query::parse_query(query_str);

    if let Query::Stats = query {
        print_stats(&graph);
        return Ok(());
    }

    let results = query::execute(&graph, &query);

    if results.is_empty() {
        eprintln!("{} No results found for: {}", "=>".yellow().bold(), query_str);
        return Ok(());
    }

    eprintln!(
        "{} Found {} result(s) for: {}",
        "=>".green().bold(),
        results.len(),
        query_str
    );
    eprintln!();

    for (i, result) in results.iter().take(limit).enumerate() {
        let kind_str = format!("[{}]", result.kind).dimmed();
        let layer_str = format!("({})", result.layer).dimmed();
        let location = format!(
            "{}:{}..{}",
            result.file_path, result.line_range.start, result.line_range.end
        )
        .dimmed();

        println!(
            "  {} {} {} {} {}",
            format!("{:>3}.", i + 1).bold(),
            result.name.cyan().bold(),
            kind_str,
            layer_str,
            location,
        );

        if let Some(ref rel) = result.relationship {
            println!("       {}", rel.dimmed());
        }
    }

    if results.len() > limit {
        eprintln!(
            "\n  ... and {} more results (use -n to show more)",
            results.len() - limit
        );
    }

    Ok(())
}

fn cmd_stats(path: &PathBuf) -> Result<()> {
    eprintln!("{} Analyzing {}...", "=>".green().bold(), path.display());
    let graph = CodeGraph::analyze(path)?;
    print_stats(&graph);
    Ok(())
}

fn cmd_export(path: &PathBuf, format: &str, output: Option<&std::path::Path>) -> Result<()> {
    let graph = CodeGraph::analyze(path)?;

    let fmt = ExportFormat::from_str(format)
        .ok_or_else(|| anyhow::anyhow!("Unknown format: {}. Use json, dot, mermaid, or csv", format))?;

    if let Some(out_path) = output {
        export::export_to_file(&graph, fmt, out_path)?;
        eprintln!("{} Exported to {}", "=>".green().bold(), out_path.display());
    } else {
        let content = export::export_to_string(&graph, fmt)?;
        println!("{}", content);
    }

    Ok(())
}

fn print_stats(graph: &CodeGraph) {
    let stats = graph.stats();
    let kg = graph.to_knowledge_graph();

    println!();
    println!("  {}", "Knowledge Graph Statistics".bold().underline());
    println!();
    println!("  {}  {}", "Root:".bold(), graph.root_path().display());
    println!("  {}  {}", "Version:".bold(), kg.metadata.version);
    println!(
        "  {}  {:.2}s",
        "Duration:".bold(),
        kg.metadata.analysis_duration_ms as f64 / 1000.0
    );
    println!();

    println!("  {}", "Nodes".bold());
    println!("  {:<20} {:>6}", "Total", stats.total_nodes);
    println!("  {:<20} {:>6}", "Files", stats.files);
    println!("  {:<20} {:>6}", "Functions", stats.functions);
    println!("  {:<20} {:>6}", "Methods", stats.methods);
    println!("  {:<20} {:>6}", "Classes", stats.classes);
    println!("  {:<20} {:>6}", "Structs", stats.structs);
    println!("  {:<20} {:>6}", "Enums", stats.enums);
    println!("  {:<20} {:>6}", "Interfaces", stats.interfaces);
    println!("  {:<20} {:>6}", "Traits", stats.traits);
    println!("  {:<20} {:>6}", "Imports", stats.imports);
    println!("  {:<20} {:>6}", "Exports", stats.exports);
    println!("  {:<20} {:>6}", "Constants", stats.constants);
    println!("  {:<20} {:>6}", "Variables", stats.variables);
    println!("  {:<20} {:>6}", "Type Aliases", stats.type_aliases);
    println!("  {:<20} {:>6}", "Modules", stats.modules);
    println!();

    println!("  {}", "Edges".bold());
    println!("  {:<20} {:>6}", "Total", stats.total_edges);
    println!();

    if !stats.languages.is_empty() {
        println!("  {}", "Languages".bold());
        for (lang, count) in &stats.languages {
            println!("  {:<20} {:>6}", format!("{}", lang), count);
        }
        println!();
    }

    if !stats.layers.is_empty() {
        println!("  {}", "Architecture Layers".bold());
        for (layer, count) in &stats.layers {
            println!("  {:<20} {:>6}", format!("{}", layer), count);
        }
        println!();
    }
}
