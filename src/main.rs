mod cgi;
mod geometry;
mod marking;
mod maze;
mod mesh;
mod step;

use clap::Parser;
use mesh::Mesh;
use std::error::Error;
use std::fs::File;
use std::io::{self, BufWriter};
use std::path::PathBuf;

#[derive(Parser)]
#[command(version, about)]
struct Options {
    /// Render the standalone CGI form.
    #[arg(long)]
    web_form: bool,
    /// Process a query string as CGI.
    #[arg(long, hide = true)]
    cgi: bool,
    /// Write an HTTP attachment header with stdout output.
    #[arg(long)]
    mime: bool,
    /// Select binary STL explicitly (also the default stdout format).
    #[arg(long, short = 'l')]
    stl: bool,
    /// Output path (.step, .stp or .stl). Defaults to binary STL on stdout.
    #[arg(long, short = 'o')]
    out_file: Option<PathBuf>,
    /// Component to export, counted from the core (0 exports all).
    #[arg(long, short = 'n', default_value_t = 0)]
    part: usize,
    /// Total number of nested components.
    #[arg(long, short = 'm', default_value_t = 2, value_parser = clap::value_parser!(u8).range(2..=12))]
    parts: u8,
    /// Start with a maze on the inner face of the second component.
    #[arg(long, short)]
    inside: bool,
    /// Alternate inside and outside maze surfaces as the layers nest.
    #[arg(long, short)]
    flip: bool,
    /// Make the innermost piece a solid plug. Contents go in the next piece.
    #[arg(long, short = 'q')]
    core_solid: bool,
    /// Extra space beyond the contents (mm).
    #[arg(long, short = 'C', default_value_t = 0.0)]
    core_gap: f64,
    /// Axial clearance between nested floors (mm).
    #[arg(long, short = 'Z', default_value_t = 0.4)]
    base_gap: f64,
    /// Minimum distance from the top of the track to the maze branches (mm).
    #[arg(long, short = 'M', default_value_t = 1.0)]
    maze_margin: f64,
    /// End the maze in a vertical parking channel.
    #[arg(long, short = 'v')]
    park_vertical: bool,
    /// Height of the optional snap ridge in the parking groove (mm).
    #[arg(long, short = 'p', default_value_t = 0.0)]
    park_thickness: f64,
    /// Use the same bevel on both sides of each groove.
    #[arg(long)]
    symmetric_cut: bool,
    /// Widen the hidden grip shoulders as far as the next layer allows.
    #[arg(long, short = 'W')]
    base_wide: bool,
    /// Generate straight test tracks for checking printer clearances.
    #[arg(long, short = 'Q')]
    test: bool,
    /// Extra radial clearance at the nub tip (mm).
    #[arg(long, short = 'y', default_value_t = 0.1)]
    nub_r_clearance: f64,
    /// Extra axial clearance at the nub (mm).
    #[arg(long, default_value_t = 0.2)]
    nub_z_clearance: f64,
    /// Bevel the exposed bottom edges by this distance (mm).
    #[arg(long, short = 'r', default_value_t = 2.0)]
    outer_round: f64,
    /// Depth of the grip recess, in mm.
    #[arg(long, short = 'G', default_value_t = 0.0)]
    grip_depth: f64,
    /// End engraving, from outermost inward, separated by backslashes.
    #[arg(long, short = 'E')]
    text_end: Option<String>,
    /// Engrave text on the inside floor.
    #[arg(long, short = 'I')]
    text_inside: Option<String>,
    /// Outer face labels, separated by backslashes.
    #[arg(long, short = 'S')]
    text_side: Option<String>,
    /// A TrueType or OpenType font file for side and inside text.
    #[arg(long, short = 'F')]
    text_font: Option<PathBuf>,
    /// A TrueType or OpenType font file for end text.
    #[arg(long, short = 'e')]
    text_font_end: Option<PathBuf>,
    /// Text engraving or relief depth (mm).
    #[arg(long, short = 'D', default_value_t = 0.5)]
    text_depth: f64,
    /// Scale side text as a percentage of the face width.
    #[arg(long, short = 'T', default_value_t = 100.0)]
    text_side_scale: f64,
    /// Raise side text instead of engraving it.
    #[arg(long, short = 'O')]
    text_outset: bool,
    /// Soften the edges of the lettering for a beveled engraving.
    #[arg(long, short = 'd')]
    text_slow: bool,
    /// Engrave the AJK mark on the outermost cap's inside floor.
    #[arg(long, short = 'A', conflicts_with = "aa_logo")]
    ajk_logo: bool,
    /// Engrave the A&A mark on the outermost cap's inside floor.
    #[arg(long, short = 'a')]
    aa_logo: bool,
    /// Inside logo engraving depth (mm).
    #[arg(long, short = 'L', default_value_t = 0.6)]
    logo_depth: f64,
    /// Omit RevK's A-shaped groove at the park point.
    #[arg(long)]
    no_a: bool,
    /// Reproduce the same puzzle.
    #[arg(long)]
    seed: Option<u64>,
    /// Core cavity diameter (mm).
    #[arg(long, short = 'c', default_value_t = 30.0)]
    core_diameter: f64,
    /// Core cavity height (mm).
    #[arg(long, default_value_t = 50.0)]
    core_height: f64,
    /// Height of the exposed core grip (mm).
    #[arg(long, short = 'b', default_value_t = 10.0)]
    base_height: f64,
    #[arg(long, short = 'B', default_value_t = 1.6)]
    base_thickness: f64,
    #[arg(long, short = 'w', default_value_t = 1.2)]
    part_thickness: f64,
    #[arg(long, short = 't', default_value_t = 2.0)]
    maze_thickness: f64,
    #[arg(long, short = 'z', default_value_t = 3.0)]
    maze_step: f64,
    /// Radial clearance (mm).
    #[arg(long, short = 'g', default_value_t = 0.4)]
    clearance: f64,
    /// Halve the radial clearance for resin printing.
    #[arg(long, short = 'R')]
    resin: bool,
    #[arg(long, short = 'N', default_value_t = 2, value_parser = clap::value_parser!(u8).range(1..=8))]
    nubs: u8,
    /// Total axial rise around the circumference, in maze steps.
    #[arg(long, short = 'H', default_value_t = 2, value_parser = clap::value_parser!(u8).range(0..=16))]
    helix: u8,
    /// Number of flat exterior sides (0 is round).
    #[arg(long, short = 's', default_value_t = 7, value_parser = clap::value_parser!(u8).range(0..=64))]
    outer_sides: u8,
    /// Bias toward continuing the current path.
    #[arg(long, short = 'X', default_value_t = 5, allow_negative_numbers = true, value_parser = clap::value_parser!(i32).range(-10..=50))]
    maze_complexity: i32,
}

fn main() -> Result<(), Box<dyn Error>> {
    let options = Options::parse();
    if options.cgi {
        return cgi::run();
    }
    if options.web_form {
        return Ok(cgi::form(io::stdout().lock())?);
    }
    run(options)
}

fn run(options: Options) -> Result<(), Box<dyn Error>> {
    let step = match options
        .out_file
        .as_deref()
        .and_then(|path| path.extension())
    {
        Some(ext) if ext.eq_ignore_ascii_case("step") || ext.eq_ignore_ascii_case("stp") => true,
        Some(ext) if ext.eq_ignore_ascii_case("stl") => false,
        Some(_) => return Err("output file must end in .step, .stp or .stl".into()),
        None => false,
    };
    if options.mime && options.out_file.is_some() {
        return Err("--mime requires output on stdout".into());
    }
    if step && options.stl {
        return Err("--stl conflicts with a STEP output path".into());
    }
    let meshes = geometry::generate(&options, options.seed.unwrap_or_else(rand::random))?;
    if let Some(path) = options.out_file {
        let out = BufWriter::new(File::create(path)?);
        if step {
            step::write(&meshes, out, options.part.max(1))?;
        } else {
            Mesh::write_stl(&meshes, out)?;
        }
    } else {
        let mut out = BufWriter::new(io::stdout().lock());
        if options.mime {
            cgi::attachment(&mut out, false)?;
        }
        Mesh::write_stl(&meshes, out)?;
    }
    Ok(())
}
