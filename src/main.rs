mod ai;
mod beat_pulse;
mod bvh;
mod cad;
mod check;
mod csg;
mod delay;
mod dxv;
mod export;
mod fx;
mod gears;
mod geo_architect;
mod hallucinate;
mod image;
mod img2d;
mod jobs;
mod json;
mod lighting;
mod liquid;
mod material_dyn;
mod math;
mod mcp;
mod mesh;
mod parametric_geo;
mod presets;
mod render;
mod rot_engine;
mod scene;
mod script;
mod server;
mod trifx;
mod video;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use crate::cad::{import_cad_file, measure_scene_json};
use crate::check::check_scene;
use crate::export::export_scene;
use crate::image::{save_exr, save_gif};
use crate::render::{render_scene, render_scene_hdr, RenderOptions};
use crate::script::eval_script_at;
use crate::server::{run_server, ServerConfig};

pub const SPEC_TEXT: &str = r##"JACKJESTER — SCENE SCRIPT SPECIFICATION (Z-up, right-handed, meters)

STATEMENTS
  let x = <expr>                        Bind scalar, list, shape, or material (not added to scene)
  mat name = mat(...)                   Define reusable named material
  part name = <shape_expr>              Add named 3D solid/sheet to the scene
  for i in 0..8 { ... }                 Loop (0..N exclusive)
  camera [name](pos=[x,y,z], target=[x,y,z], fov=40, aperture=0.0, focus=dist)
  light area(pos=[x,y,z], target=[x,y,z], size=[w,h], power=40, color="#fff")
  light point(pos=[x,y,z], power=50, radius=0.05, color="#fff")
  light sun(dir=[x,y,z], power=4, angle=1.5, color="#fff6e5")
  env studio(intensity=1.0, warmth=0.15)
  env sky(sun_dir=[0.5,-0.4,0.65], turbidity=2.5, exposure=1.0)
  env gradient(zenith="#1d3566", horizon="#c5d6e8", ground="#22201e", intensity=1.0)
  env solid(color="#000000")
  env hdri("path/to/env.hdr", intensity=1.0, rotation=0)
  render(width=800, height=600, spp=48, bounces=8, denoise=true, exposure=1.0)
  animate(frames=24, fps=24)

PRIMITIVES (all closed & watertight except plane/disc)
  box(w, d, h, bevel=0, segs=3)         Centered box (optional rounded/chamfered bevel)
  cube(size, bevel=0, segs=3)           Centered cube
  sphere(r, segs=36)                    UV sphere
  cylinder(r, h, segs=36)               Cylinder (or cylinder(r1=..., r2=..., h=...) frustum)
  cone(r, h, segs=36)                   Cone along Z
  prism(sides, r, h)                    Regular N-sided prism
  torus(major, minor, segs=40, tube_segs=24)
  capsule(r, h, segs=32)                Pill / capsule along Z
  extrude(points=[[x,y],...], h)        Extrude any simple 2D polygon (convex or concave)
  lathe(points=[[r,z],...], segs=40)    Surface of revolution around Z (vases, glasses, bowls)
  plane(w, d) / disc(r, segs=48)        Thin ground/backdrop sheets
  mesh(verts=[[x,y,z],...], faces=[[a,b,c],...])

PIPE TRANSFORMS & CSG BOOLEANS
  | move(x, y, z)                       Translate (aliases: translate, at)
  | rot(rx, ry, rz)                     Rotate in degrees (aliases: rotate, rot_x, rot_y, rot_z)
  | scale(s) or scale(sx, sy, sz)       Scale
  | ground() or align_z(z)              Place bottom of bounding box at z=0 (or z)
  | center()                            Center bounding box at origin
  | mirror("x", keep=false)             Mirror across x, y, or z
  | array(count, dx, dy, dz)            Linear repeat
  | radial(count, radius=0)             Circular repeat around Z
  | union(other)  or  a + b             CSG boolean union (watertight)
  | cut(other)    or  a - b             CSG boolean subtract/difference (aliases: sub, subtract)
  | intersect(other)                    CSG boolean intersection
  | smooth(angle=60) / flat()           Auto-smooth crease angle (degrees)
  | flip()                              Invert face normals

MATERIALS
  | mat(color="#hex"|[r,g,b], metallic=0, roughness=0.4, transmission=0, ior=1.5,
        absorption=[r,g,b], clearcoat=0, clearcoat_roughness=0.05, emit="#hex",
        emit_strength=1, subsurface=0, bump=0, bump_scale=12,
        tex="checker"|"wood"|"marble"|"noise", color2="#hex", tex_scale=6)
  Built-in presets (usable directly as `| gold` or `| glass(ior=1.6)`):
    matte, clay, plastic, ceramic, gold, brushed_gold, silver, chrome, steel,
    copper, brass, glass, frosted_glass, crystal, water, emerald_glass,
    amber_glass, wood, marble, wax, jade, rubber, concrete

ANIMATION & MATH
  Built-in variables: t (0..1), frame (0..N-1), time (sec), pi, tau
  Functions: sin, cos, tan, sqrt, abs, floor, ceil, deg, rad, min, max, clamp, lerp, pow
  Tips:
    - Oversize CSG cutters by +0.002 m to avoid coplanar artifacts.
    - Use `| ground()` so parts sit flush on z=0 without floating.
    - Run `bobby check <file> --json` before rendering to catch open meshes or near-touch gaps.
"##;

fn print_usage() {
    eprintln!(
        r#"JackJester (bobby {}) — Standalone AI-driven 3D modeling, CAD, motion FX & rendering studio

USAGE:
  bobby check      <scene.bobby> [--json] [--t <0..1>]
  bobby cameras    <scene.bobby> [--json]
  bobby measure    <scene.bobby|part.step|part.stl|part.obj|part.3mf|part.ply|part.dxf> [--units mm|m|in] [--json]
  bobby preset     <list|create|show|duplicate|rename|delete> [args...]
  bobby variations [--count 6] [--seed 42] [--min-angle 0] [--max-angle 360] [--axes xyz] [--seamless] [--json]
  bobby trifx      inspect <scene.bobby> [--part <name>] [--limit 32] [--json]
  bobby gears      inspect <scene.bobby> [--scope auto|parts12|triangles12] [--json]
  bobby video      <capabilities|render> [args...] (DXV 3 w/ Alpha, MOV ProRes 422/4444/XQ, MP4 H.264/HEVC, WebM VP9/AV1, PNG/EXR Seq)
  bobby render     <scene.bobby> -o <out.png|out.exr|out.gif|out.mp4|out.mov|out.webm> [options]
  bobby export     <scene.bobby> -o <out.glb|out.stl|out.obj|out.3mf|out.ply|out.usda|out.usdz> [--scale <f>]
  bobby preview    <scene.bobby> [--port 8080] [--width 640] [--height 480] [--spp 24]
  bobby serve      [--port 8080] [--host 127.0.0.1]
  bobby mcp        (Model Context Protocol JSON-RPC 2.0 server over stdio)
  bobby spec       (Print compact scene scripting language reference)

RENDER OPTIONS:
  -o, --out <path>       Output path (.png, .exr, .ppm, .gif, .mp4, .mov, .webm)
  --out-dir <dir>        Output directory for frame sequences or --compare views
  --mode <mode>          Render mode: pathtrace | shader | wireframe | xray
  --shader-style <name>  Shader preset: hologram | plasma | cyber_grid | iridescent | noise_warp | neon_pulse
  --tri-preset <name>    Per-triangle FX: explode | spin | echo | wave | scatter | reassemble | morph | random | radial | noise
  --tri-intensity <f>    Per-triangle animation intensity (0..4)
  --tri-seed <n>         Deterministic seed for per-triangle randomization
  --tri-pct <0..1>       Fraction of triangles affected
  --tri-pivot <mode>     Pivot: centroid | vertex | origin
  --gear-mode <mode>     12-triangle gear train: jacker_iris | alternating_mesh | synchronized | sequential_cascade | coupled_chain | planetary_counter | independent
  --gear-scope <scope>   auto | parts12 | triangles12 (groups of 12 triangles around individual centroids)
  --gear-motion <type>   continuous | oscillate | ratchet
  --gear-speed <f>       Master motor speed (default: 1.0)
  --gear-range <deg>     Gear rotation range in degrees (default: 360)
  --fx-preset <name>     Projection FX preset: tunnel_vortex | cyber_contour | psychedelic_echo | xray_pulse | particle_swarm | kinetic_mandala
  --fx-seed <n>          Deterministic seed for procedural FX / randomisation
  --fx-prompt <text>     Generate FX stack from natural-language description
  --rpm <f>              Precision rotation speed in RPM (1 RPM = 6 deg/s)
  --deg-per-sec <f>      Precision rotation speed in degrees/second
  --rot-formula <name>   sine_harmonic | cosine_wave | continuous_spin | harmonic_blend | radial_ripple | neighbor_coupled
  --rot-pattern <name>   seeded_harmonic | grouped | sequential | radial | alternating
  --rot-easing <name>    smoothstep | sine_ease | linear | ease_in_out
  --rot-seed <n>         Deterministic seed for formula-based rotation
  --rot-var x,y,z        Apply rotation variation angles in degrees (e.g. 45,180,270)
  --1080p | --1440p | --4k | --8k   High-resolution output presets (auto-tiled for 4K/8K)
  --tiled [--tile-size]  Memory-efficient tiled renderer (ideal for 4K/8K on M1)
  --camera <name>        Select named camera
  --compare <c1,c2,...>  Render multiple cameras into --out-dir for comparison
  --projection <mode>    Override projection: perspective | ortho
  --ortho-scale <m>      Visible vertical height in meters for ortho projection
  --focal-length <mm>    Override 35mm-equivalent focal length
  --aspect <ratio>       Aspect preset: 1:1 | 16:9 | 9:16 | 4:3 | 4:5
  --crop x0,y0,x1,y1     Normalized composition crop rectangle in [0..1]
  --width <px>           Override image width
  --height <px>          Override image height
  --spp <n>              Override samples per pixel
  --transparent          Render RGBA with transparent background & glass/shadow alpha
  --premultiplied        Use premultiplied alpha workflow (implies --transparent)
  --range <s..e>         Frame range subset (e.g. 0..12)
  --frames <n>           Total animation frames
  --fps <n>              Animation framerate (default: 24)
"#,
        env!("CARGO_PKG_VERSION")
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || matches!(args[0].as_str(), "-h" | "--help" | "help") {
        print_usage();
        return;
    }

    let res = match args[0].as_str() {
        "spec" => {
            println!("{}", SPEC_TEXT);
            Ok(())
        }
        "check" => cmd_check(&args[1..]),
        "cameras" => cmd_cameras(&args[1..]),
        "measure" => cmd_measure(&args[1..]),
        "preset" | "presets" => cmd_preset(&args[1..]),
        "variations" => cmd_variations(&args[1..]),
        "trifx" => cmd_trifx(&args[1..]),
        "gears" => cmd_gears(&args[1..]),
        "video" => cmd_video(&args[1..]),
        "render" => cmd_render(&args[1..]),
        "export" => cmd_export(&args[1..]),
        "preview" => cmd_preview(&args[1..]),
        "serve" => cmd_serve(&args[1..]),
        "mcp" => mcp::run_mcp_server(),
        other => Err(format!("unknown subcommand '{}' (run `bobby --help`)", other)),
    };

    if let Err(e) = res {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    }
}

fn read_script_arg(path_str: &str) -> Result<(String, Option<PathBuf>), String> {
    if path_str == "-" {
        use std::io::Read;
        let mut s = String::new();
        std::io::stdin().read_to_string(&mut s).map_err(|e| e.to_string())?;
        Ok((s, None))
    } else {
        let p = PathBuf::from(path_str);
        let s = std::fs::read_to_string(&p)
            .map_err(|e| format!("failed to read '{}': {}", p.display(), e))?;
        Ok((s, p.parent().map(|d| d.to_path_buf())))
    }
}

fn cmd_preset(args: &[String]) -> Result<(), String> {
    let work_dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let sub = args.first().map(|s| s.as_str()).unwrap_or("list");
    let as_json = args.iter().any(|a| a == "--json");
    match sub {
        "list" => {
            let list = presets::list_presets(&work_dir);
            if as_json {
                let mut o = json::Json::obj();
                o.insert("presets", json::Json::arr(list.iter().map(|p| p.to_json()).collect()));
                println!("{}", o.to_string_pretty());
            } else {
                println!("Shape Presets ({}):", list.len());
                for p in list {
                    println!("  - {:<20} | part: {:<16} | mode: {:<10} | tri_fx: {}", p.name, p.part_name, p.render_mode, p.tri_fx.behavior.as_str());
                }
            }
            Ok(())
        }
        "create" => {
            let scene_path = args.get(1).ok_or("usage: bobby preset create <scene.bobby> <part_name> <preset_name>")?;
            let part_name = args.get(2).ok_or("missing <part_name>")?;
            let preset_name = args.get(3).ok_or("missing <preset_name>")?;
            let (src, base_dir) = read_script_arg(scene_path)?;
            let sc = eval_script_at(&src, base_dir.as_deref(), 0.0, 0, 0.0).map_err(|e| e.to_string())?;
            let mat_name = sc.parts.iter().find(|p| p.name == *part_name).map(|p| p.material.name.clone()).unwrap_or_else(|| "chrome".into());
            let preset = presets::ShapePreset {
                name: preset_name.clone(),
                description: format!("Procedural shape preset extracted from {}", scene_path),
                part_name: part_name.clone(),
                script_source: src.clone(),
                part_snippet: presets::extract_part_snippet(&src, part_name),
                material: mat_name,
                render_mode: "pathtrace".into(),
                shader_config: json::Json::obj(),
                tri_fx: trifx::TriFxConfig::default(),
                rotation_variation: None,
                default_width: sc.settings.width,
                default_height: sc.settings.height,
                default_spp: sc.settings.spp,
                default_transparent: sc.settings.transparent,
            };
            let saved = presets::save_preset(&work_dir, &preset)?;
            if as_json {
                println!("{}", preset.to_json().to_string_pretty());
            } else {
                println!("Saved reusable shape preset '{}' -> {}", preset.name, saved.display());
            }
            Ok(())
        }
        "show" => {
            let name = args.get(1).ok_or("usage: bobby preset show <name>")?;
            let p = presets::load_preset(&work_dir, name)?;
            println!("{}", p.to_json().to_string_pretty());
            Ok(())
        }
        "duplicate" => {
            let old_n = args.get(1).ok_or("usage: bobby preset duplicate <old> <new>")?;
            let new_n = args.get(2).ok_or("missing <new>")?;
            let p = presets::duplicate_preset(&work_dir, old_n, new_n)?;
            println!("Duplicated preset '{}' -> '{}'", old_n, p.name);
            Ok(())
        }
        "rename" => {
            let old_n = args.get(1).ok_or("usage: bobby preset rename <old> <new>")?;
            let new_n = args.get(2).ok_or("missing <new>")?;
            let p = presets::rename_preset(&work_dir, old_n, new_n)?;
            println!("Renamed preset '{}' -> '{}'", old_n, p.name);
            Ok(())
        }
        "delete" => {
            let name = args.get(1).ok_or("usage: bobby preset delete <name>")?;
            presets::delete_preset(&work_dir, name)?;
            println!("Deleted preset '{}'", name);
            Ok(())
        }
        other => Err(format!("unknown preset subcommand '{}'", other)),
    }
}

fn cmd_variations(args: &[String]) -> Result<(), String> {
    let mut params = presets::RotationGenParams::default();
    let mut as_json = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "generate" => {}
            "--json" => as_json = true,
            "--count" => { i += 1; params.count = args.get(i).ok_or("--count requires value")?.parse().map_err(|_| "invalid --count")?; }
            "--seed" => { i += 1; params.seed = args.get(i).ok_or("--seed requires value")?.parse().map_err(|_| "invalid --seed")?; }
            "--min-angle" => { i += 1; params.min_angle = args.get(i).ok_or("--min-angle requires value")?.parse().map_err(|_| "invalid --min-angle")?; }
            "--max-angle" => { i += 1; params.max_angle = args.get(i).ok_or("--max-angle requires value")?.parse().map_err(|_| "invalid --max-angle")?; }
            "--min-speed" => { i += 1; params.min_speed = args.get(i).ok_or("--min-speed requires value")?.parse().map_err(|_| "invalid --min-speed")?; }
            "--max-speed" => { i += 1; params.max_speed = args.get(i).ok_or("--max-speed requires value")?.parse().map_err(|_| "invalid --max-speed")?; }
            "--intensity" => { i += 1; params.intensity = args.get(i).ok_or("--intensity requires value")?.parse().map_err(|_| "invalid --intensity")?; }
            "--axes" => { i += 1; params.axes = args.get(i).ok_or("--axes requires x|y|z|xyz")?.to_lowercase(); }
            "--independent" => params.combined_axes = false,
            "--seamless" => params.seamless = true,
            "--no-seamless" => params.seamless = false,
            other => return Err(format!("unknown variations flag '{}'", other)),
        }
        i += 1;
    }
    let vars = presets::generate_variations(&params);
    if as_json {
        let mut o = json::Json::obj();
        o.insert("seed", (params.seed as f64).into());
        o.insert("variations", json::Json::arr(vars.iter().map(|v| v.to_json()).collect()));
        println!("{}", o.to_string_pretty());
    } else {
        println!("Procedural Rotation Variations (seed={}, seamless={}):", params.seed, params.seamless);
        println!("  {:>4} | {:>6} | {:>6} | {:>6} | {:>5} | {:>5} | {:>6}", "Var", "X", "Y", "Z", "Speed", "Dir", "Phase");
        for v in &vars {
            println!(
                "  {:>4} | {:>5.0}° | {:>5.0}° | {:>5.0}° | {:>4.1}x | {:>5} | {:>5.2}",
                format!("{:02}", v.id), v.x_deg, v.y_deg, v.z_deg, v.speed,
                if v.direction < 0.0 { "CCW" } else { "CW" }, v.phase_offset
            );
        }
    }
    Ok(())
}

fn cmd_trifx(args: &[String]) -> Result<(), String> {
    let mut input: Option<String> = None;
    let mut part: Option<String> = None;
    let mut limit = 24usize;
    let mut as_json = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "inspect" => {}
            "--json" => as_json = true,
            "--part" => { i += 1; part = args.get(i).cloned(); }
            "--limit" => { i += 1; limit = args.get(i).ok_or("--limit requires number")?.parse().map_err(|_| "invalid --limit")?; }
            s if !s.starts_with('-') && input.is_none() => input = Some(s.to_string()),
            other => return Err(format!("unknown trifx flag '{}'", other)),
        }
        i += 1;
    }
    let path_str = input.ok_or("usage: bobby trifx inspect <scene.bobby> [--part name] [--limit 24] [--json]")?;
    let (src, base_dir) = read_script_arg(&path_str)?;
    let sc = eval_script_at(&src, base_dir.as_deref(), 0.0, 0, 0.0).map_err(|e| e.to_string())?;
    let info = trifx::inspect_triangles_json(&sc, part.as_deref(), limit);
    if as_json {
        println!("{}", info.to_string_pretty());
    } else {
        println!(
            "Scene '{}' — Total Addressable Triangles: {}",
            path_str,
            info.get("total_triangles").and_then(|v| v.as_u64()).unwrap_or(0)
        );
        if let Some(parts) = info.get("parts").and_then(|v| v.as_arr()) {
            for p in parts {
                println!(
                    "  • {:<20} {:>6} tris",
                    p.get("name").and_then(|v| v.as_str()).unwrap_or("?"),
                    p.get("triangle_count").and_then(|v| v.as_u64()).unwrap_or(0)
                );
            }
        }
    }
    Ok(())
}

fn parse_res_preset(s: &str) -> Option<(usize, usize)> {
    match s.trim().to_lowercase().as_str() {
        "720p" | "hd" => Some((1280, 720)),
        "1080p" | "fhd" | "fullhd" => Some((1920, 1080)),
        "1440p" | "2k" | "qhd" => Some((2560, 1440)),
        "2160p" | "4k" | "uhd" => Some((3840, 2160)),
        "2880p" | "5k" => Some((5120, 2880)),
        "4320p" | "8k" => Some((7680, 4320)),
        other => {
            let (a, b) = other.split_once('x')?;
            Some((a.parse().ok()?, b.parse().ok()?))
        }
    }
}

fn cmd_video(args: &[String]) -> Result<(), String> {
    let sub = args.first().map(|s| s.as_str()).unwrap_or("capabilities");
    if sub == "capabilities" || sub == "caps" {
        let caps = video::detect_video_capabilities();
        println!("{}", caps.to_json().to_string_pretty());
        return Ok(());
    }

    let rest = if sub == "render" { &args[1..] } else { args };
    let mut input: Option<String> = None;
    let mut output: Option<PathBuf> = None;
    let mut vcfg = video::VideoEncodeConfig::default();
    let mut width = 1920usize;
    let mut height = 1080usize;
    let mut spp = 24usize;
    let mut bounces = 6usize;
    let mut duration_sec: Option<f64> = None;
    let mut frames_opt: Option<usize> = None;
    let mut start_frame = 0usize;
    let mut end_frame: Option<usize> = None;
    let mut frame_step = 1usize;
    let mut playback_speed = 1.0f64;
    let mut seamless = true;
    let mut motion_blur = 1usize;
    let mut shutter_angle = 180.0f64;
    let mut premultiplied = false;
    let mut denoise = true;
    let mut render_mode = render::RenderMode::PathTrace;
    let mut style_cfg = render::RenderStyleConfig::default();
    let mut camera: Option<String> = None;
    let mut gear_cfg = gears::GearSystemConfig::default();
    let mut tri_cfg = trifx::TriFxConfig::default();
    let mut resume = false;
    let mut workflow = "final".to_string();
    let mut codec_explicit = false;
    let mut fx_preset: Option<String> = None;
    let mut fx_seed: u64 = 42;
    let mut fx_prompt: Option<String> = None;
    let mut prec_rot_cfg = rot_engine::PrecisionRotationConfig::default();
    let mut prec_rot_explicit = false;

    let mut i = 0;
    while i < rest.len() {
        match rest[i].as_str() {
            "-o" | "--out" => { i += 1; output = Some(PathBuf::from(rest.get(i).ok_or("-o requires path")?)); }
            "--format" => { i += 1; vcfg.format = rest.get(i).ok_or("--format requires dxv|mov|mp4|webm|png_seq|exr_seq")?.to_lowercase(); }
            "--codec" => { i += 1; vcfg.codec = rest.get(i).ok_or("--codec requires name")?.to_lowercase(); codec_explicit = true; }
            "--res" | "--resolution" => {
                i += 1;
                let s = rest.get(i).ok_or("--res requires 1080p|2k|4k|5k|8k|WxH")?;
                let (w, h) = parse_res_preset(s).ok_or_else(|| format!("invalid resolution '{}'", s))?;
                width = w; height = h;
            }
            "--width" | "-w" => { i += 1; width = rest.get(i).ok_or("--width requires px")?.parse().map_err(|_| "invalid --width")?; }
            "--height" | "-h" => { i += 1; height = rest.get(i).ok_or("--height requires px")?.parse().map_err(|_| "invalid --height")?; }
            "--fps" => { i += 1; vcfg.fps = rest.get(i).ok_or("--fps requires number")?.parse().map_err(|_| "invalid --fps")?; }
            "--duration" => { i += 1; duration_sec = Some(rest.get(i).ok_or("--duration requires seconds")?.parse().map_err(|_| "invalid --duration")?); }
            "--frames" => { i += 1; frames_opt = Some(rest.get(i).ok_or("--frames requires int")?.parse().map_err(|_| "invalid --frames")?); }
            "--start" => { i += 1; start_frame = rest.get(i).ok_or("--start requires int")?.parse().map_err(|_| "invalid --start")?; }
            "--end" => { i += 1; end_frame = Some(rest.get(i).ok_or("--end requires int")?.parse().map_err(|_| "invalid --end")?); }
            "--step" => { i += 1; frame_step = rest.get(i).ok_or("--step requires int")?.parse().map_err(|_| "invalid --step")?; }
            "--speed" => { i += 1; playback_speed = rest.get(i).ok_or("--speed requires float")?.parse().map_err(|_| "invalid --speed")?; }
            "--loops" | "--loop-count" => { i += 1; vcfg.loop_count = rest.get(i).ok_or("--loops requires int")?.parse().map_err(|_| "invalid --loops")?; }
            "--seamless" => seamless = true,
            "--no-seamless" => seamless = false,
            "--spp" => { i += 1; spp = rest.get(i).ok_or("--spp requires int")?.parse().map_err(|_| "invalid --spp")?; }
            "--bounces" => { i += 1; bounces = rest.get(i).ok_or("--bounces requires int")?.parse().map_err(|_| "invalid --bounces")?; }
            "--no-denoise" => denoise = false,
            "--motion-blur" => { i += 1; motion_blur = rest.get(i).ok_or("--motion-blur requires 1..9")?.parse().map_err(|_| "invalid --motion-blur")?; }
            "--shutter" => { i += 1; shutter_angle = rest.get(i).ok_or("--shutter requires degrees")?.parse().map_err(|_| "invalid --shutter")?; }
            "--transparent" | "--alpha" => vcfg.transparent = true,
            "--premultiplied" => { vcfg.transparent = true; premultiplied = true; }
            "--bitrate" => { i += 1; vcfg.bitrate_mbps = rest.get(i).ok_or("--bitrate requires Mbps")?.parse().map_err(|_| "invalid --bitrate")?; }
            "--vbr" => vcfg.bitrate_mode = "vbr".into(),
            "--cbr" => vcfg.bitrate_mode = "cbr".into(),
            "--crf" => { i += 1; vcfg.crf = rest.get(i).ok_or("--crf requires 0..51")?.parse().map_err(|_| "invalid --crf")?; }
            "--bit-depth" => { i += 1; vcfg.bit_depth = rest.get(i).ok_or("--bit-depth requires 8|10|12")?.parse().map_err(|_| "invalid --bit-depth")?; }
            "--hw" => vcfg.hw_accel = true,
            "--sw" => vcfg.hw_accel = false,
            "--audio" => { i += 1; vcfg.audio_path = Some(rest.get(i).ok_or("--audio requires path")?.clone()); }
            "--bg" => { i += 1; vcfg.bg_hex = rest.get(i).ok_or("--bg requires #RRGGBB")?.clone(); }
            "--mode" => { i += 1; render_mode = render::RenderMode::from_str(rest.get(i).ok_or("--mode requires pathtrace|shader|wireframe|xray")?); }
            "--shader-style" => { i += 1; style_cfg.shader_style = rest.get(i).ok_or("--shader-style requires name")?.to_lowercase(); }
            "--camera" => { i += 1; camera = Some(rest.get(i).ok_or("--camera requires name")?.clone()); }
            "--gear-mode" => { i += 1; gear_cfg.mode = gears::GearTrainMode::from_str(rest.get(i).ok_or("--gear-mode requires mode")?); }
            "--gear-motion" => { i += 1; gear_cfg.motion_type = gears::GearMotionType::from_str(rest.get(i).ok_or("--gear-motion requires type")?); }
            "--gear-range" => { i += 1; gear_cfg.range_deg = rest.get(i).ok_or("--gear-range requires deg")?.parse().map_err(|_| "invalid --gear-range")?; }
            "--tri-preset" => { i += 1; tri_cfg.behavior = trifx::TriBehavior::from_str(rest.get(i).ok_or("--tri-preset requires name")?); tri_cfg.intensity = 1.0; }
            "--fx-preset" => { i += 1; fx_preset = Some(rest.get(i).ok_or("--fx-preset requires name")?.clone()); }
            "--fx-seed" => { i += 1; fx_seed = rest.get(i).ok_or("--fx-seed requires integer")?.parse().map_err(|_| "invalid --fx-seed")?; }
            "--fx-prompt" => { i += 1; fx_prompt = Some(rest.get(i).ok_or("--fx-prompt requires text")?.clone()); }
            "--rpm" => {
                i += 1;
                let r: f64 = rest.get(i).ok_or("--rpm requires float")?.parse().map_err(|_| "invalid --rpm")?;
                prec_rot_cfg.rpm = r;
                prec_rot_cfg.deg_per_sec = r * 6.0;
                prec_rot_cfg.speed_unit = "rpm".into();
                prec_rot_cfg.enabled = true;
                prec_rot_explicit = true;
            }
            "--deg-per-sec" => {
                i += 1;
                let d: f64 = rest.get(i).ok_or("--deg-per-sec requires float")?.parse().map_err(|_| "invalid --deg-per-sec")?;
                prec_rot_cfg.deg_per_sec = d;
                prec_rot_cfg.rpm = d / 6.0;
                prec_rot_cfg.speed_unit = "deg_per_sec".into();
                prec_rot_cfg.enabled = true;
                prec_rot_explicit = true;
            }
            "--rot-formula" => { i += 1; prec_rot_cfg.formula = rot_engine::FormulaType::from_str(rest.get(i).ok_or("--rot-formula requires name")?); prec_rot_cfg.enabled = true; prec_rot_explicit = true; }
            "--rot-pattern" => { i += 1; prec_rot_cfg.pattern = rot_engine::AnchorPattern::from_str(rest.get(i).ok_or("--rot-pattern requires name")?); prec_rot_cfg.enabled = true; prec_rot_explicit = true; }
            "--rot-easing" => { i += 1; prec_rot_cfg.easing = rot_engine::EasingCurve::from_str(rest.get(i).ok_or("--rot-easing requires name")?); prec_rot_cfg.enabled = true; prec_rot_explicit = true; }
            "--rot-seed" => { i += 1; prec_rot_cfg.seed = rest.get(i).ok_or("--rot-seed requires integer")?.parse().map_err(|_| "invalid --rot-seed")?; prec_rot_explicit = true; }
            "--preview" => { workflow = "preview".into(); width = width.min(1280); height = height.min(720); spp = spp.min(12); frame_step = frame_step.max(2); }
            "--resume" => resume = true,
            s if !s.starts_with('-') && input.is_none() => input = Some(s.to_string()),
            other => return Err(format!("unknown video flag '{}'", other)),
        }
        i += 1;
    }

    let path_str = input.ok_or("usage: bobby video render <scene.bobby> -o <out.mov|out.mp4|out.webm> [options]")?;
    let out_path = output.unwrap_or_else(|| PathBuf::from(format!("animation.{}", if vcfg.format == "png_seq" || vcfg.format == "exr_seq" { "seq" } else { vcfg.file_extension() })));
    if vcfg.format != "dxv" {
        if let Some(ext) = out_path.extension().and_then(|e| e.to_str()).map(|s| s.to_lowercase()) {
            if matches!(ext.as_str(), "mov" | "mp4" | "webm") {
                vcfg.format = ext;
            }
        }
    }
    if !codec_explicit {
        vcfg.codec = match vcfg.format.as_str() {
            "dxv" | "dxv3" => {
                vcfg.format = "dxv".into();
                "dxv_hq_alpha".into()
            }
            "mov" => if vcfg.transparent { "prores_4444".into() } else { "prores_422".into() },
            "webm" => "vp9".into(),
            _ => "h264".into(),
        };
    }
    if vcfg.requires_straight_alpha() {
        vcfg.transparent = true;
        premultiplied = false;
    }

    let parse_hex = |s: &str| -> math::Vec3 {
        let h = s.trim_start_matches('#');
        if h.len() == 6 {
            let r = u8::from_str_radix(&h[0..2], 16).unwrap_or(255) as f64 / 255.0;
            let g = u8::from_str_radix(&h[2..4], 16).unwrap_or(255) as f64 / 255.0;
            let b = u8::from_str_radix(&h[4..6], 16).unwrap_or(255) as f64 / 255.0;
            math::Vec3::new(r, g, b)
        } else {
            math::Vec3::new(0.05, 0.92, 0.55)
        }
    };
    let fx_stack = if let Some(ref p) = fx_prompt {
        let rec = fx::parse_fx_prompt(p);
        if duration_sec.is_none() { duration_sec = Some(rec.duration_sec); }
        render_mode = render::RenderMode::from_str(&rec.render_mode);
        style_cfg.shader_style = rec.shader_style.clone();
        style_cfg.color1 = parse_hex(&rec.color1);
        style_cfg.color2 = parse_hex(&rec.color2);
        style_cfg.glow = rec.glow;
        style_cfg.emission = rec.emission;
        Some(rec.fx_stack)
    } else if let Some(ref pname) = fx_preset {
        let rec = fx::build_projection_preset(pname, fx_seed);
        if duration_sec.is_none() { duration_sec = Some(rec.duration_sec); }
        render_mode = render::RenderMode::from_str(&rec.render_mode);
        style_cfg.shader_style = rec.shader_style.clone();
        style_cfg.color1 = parse_hex(&rec.color1);
        style_cfg.color2 = parse_hex(&rec.color2);
        style_cfg.glow = rec.glow;
        style_cfg.emission = rec.emission;
        Some(rec.fx_stack)
    } else {
        None
    };

    let (src, base_dir) = read_script_arg(&path_str)?;
    let frames = frames_opt.unwrap_or_else(|| {
        if let Some(dur) = duration_sec {
            (dur * vcfg.fps).round().max(2.0) as usize
        } else if prec_rot_explicit {
            prec_rot_cfg.duration_sec = 4.0;
            prec_rot_cfg.fps = vcfg.fps;
            prec_rot_cfg.total_frames().max(2)
        } else {
            36
        }
    });
    if prec_rot_explicit {
        prec_rot_cfg.fps = vcfg.fps;
        prec_rot_cfg.duration_sec = duration_sec.unwrap_or(frames as f64 / vcfg.fps.max(1.0));
        prec_rot_cfg.loop_duration_sec = prec_rot_cfg.duration_sec;
        prec_rot_cfg.z_deg = (prec_rot_cfg.deg_per_sec * prec_rot_cfg.duration_sec).max(30.0);
        prec_rot_cfg.seamless = seamless;
    }

    let work_dir = out_path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new(".")).to_path_buf();
    let job_stem = out_path.file_stem().and_then(|s| s.to_str()).unwrap_or("video_job").to_string();
    let jm = jobs::JobManager::new();
    let snap = jm.enqueue(jobs::JobRequest {
        label: format!("CLI Video ({})", job_stem),
        workflow,
        script: src,
        base_dir,
        output_dir: work_dir.clone(),
        video: vcfg.clone(),
        width,
        height,
        spp,
        bounces,
        denoise,
        transparent: vcfg.transparent,
        premultiplied,
        render_mode,
        style: style_cfg,
        camera_override: None,
        camera_name: camera,
        overrides: std::collections::HashMap::new(),
        tri_fx: if tri_cfg.is_active() { Some(tri_cfg) } else { None },
        gear_system: if gear_cfg.is_active() { Some(gear_cfg) } else { None },
        precision_rotation: if prec_rot_explicit && prec_rot_cfg.is_active() { Some(prec_rot_cfg) } else { None },
        fx_stack,
        dynamic_material: None,
        delay_system: None,
        beat_pulse: None,
        dynamic_lighting: None,
        liquid_sim: None,
        rotation_variation: None,
        target_part: None,
        frames,
        start_frame,
        end_frame,
        frame_step,
        fps: vcfg.fps,
        playback_speed,
        seamless,
        motion_blur_samples: motion_blur,
        shutter_angle,
        single_frame: None,
        only_frames: None,
        skip_existing: resume,
        resume_job_id: Some(format!("{}_work", job_stem)),
        t: 0.0,
        tiled: width > 2560 || height > 2560,
        tile_size: 256,
    });

    let jid = snap.id;
    loop {
        std::thread::sleep(std::time::Duration::from_millis(200));
        if let Some(j) = jm.get(&jid, false) {
            let st = j.get("status").and_then(|v| v.as_str()).unwrap_or("");
            let prog = j.get("progress").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let fd = j.get("frames_done").and_then(|v| v.as_u64()).unwrap_or(0);
            let ft = j.get("frames_total").and_then(|v| v.as_u64()).unwrap_or(1);
            eprint!("\r  [{}] {}/{} frames ({:.0}%)   ", st, fd, ft, prog);
            if matches!(st, "completed" | "failed" | "cancelled") {
                eprintln!();
                if st == "failed" {
                    return Err(j.get("error").and_then(|v| v.as_str()).unwrap_or("video job failed").to_string());
                }
                if let Some(vf) = j.get("video_file").and_then(|v| v.as_str()) {
                    if vcfg.is_video_container() && Path::new(vf) != out_path {
                        let _ = std::fs::copy(vf, &out_path);
                    }
                    eprintln!("Exported {} -> {} [{}]", vcfg.format.to_uppercase(), out_path.display(), j.get("encoder_used").and_then(|v| v.as_str()).unwrap_or("ffmpeg"));
                    if let Some(pi) = j.get("probe_info").and_then(|v| v.as_str()) {
                        eprintln!("  ffprobe: {}", pi);
                    }
                } else {
                    eprintln!("Exported {} sequence ({} frames) -> {}/{}/frames/", vcfg.format, ft, work_dir.display(), jid);
                }
                return Ok(());
            }
        }
    }
}

fn cmd_gears(args: &[String]) -> Result<(), String> {
    let mut input: Option<String> = None;
    let mut scope = gears::GearScope::Auto;
    let mut as_json = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "inspect" => {}
            "--json" => as_json = true,
            "--scope" => {
                i += 1;
                scope = gears::GearScope::from_str(args.get(i).ok_or("--scope requires auto|parts12|triangles12")?);
            }
            s if !s.starts_with('-') && input.is_none() => input = Some(s.to_string()),
            other => return Err(format!("unknown gears flag '{}'", other)),
        }
        i += 1;
    }
    let path_str = input.ok_or("usage: bobby gears inspect <scene.bobby> [--scope auto|parts12|triangles12] [--json]")?;
    let (src, base_dir) = read_script_arg(&path_str)?;
    let sc = eval_script_at(&src, base_dir.as_deref(), 0.0, 0, 0.0).map_err(|e| e.to_string())?;
    let info = gears::inspect_gear_anchors_json(&sc, scope);
    if as_json {
        println!("{}", info.to_string_pretty());
    } else {
        println!(
            "12-Triangle Mechanical Gear Anchors for '{}' (scope: {}, groups of 12: {}):",
            path_str,
            info.get("resolved_scope").and_then(|v| v.as_str()).unwrap_or("auto"),
            info.get("group_count").and_then(|v| v.as_u64()).unwrap_or(0)
        );
        if let Some(arr) = info.get("anchors").and_then(|v| v.as_arr()) {
            for a in arr.iter().take(24) {
                let slot = a.get("slot").and_then(|v| v.as_u64()).unwrap_or(0);
                let name = a.get("name").or_else(|| a.get("part")).and_then(|v| v.as_str()).unwrap_or("tri");
                let mm = a.get("anchor_mm").and_then(|v| v.as_arr()).unwrap();
                println!(
                    "  [Slot {:02}] {:<12} anchor=[{:7.2}, {:7.2}, {:6.2}] mm",
                    slot,
                    name,
                    mm[0].as_f64().unwrap_or(0.0),
                    mm[1].as_f64().unwrap_or(0.0),
                    mm[2].as_f64().unwrap_or(0.0),
                );
            }
        }
    }
    Ok(())
}

fn cmd_cameras(args: &[String]) -> Result<(), String> {
    let mut input: Option<String> = None;
    let mut as_json = false;
    for a in args {
        if a == "--json" {
            as_json = true;
        } else if !a.starts_with('-') && input.is_none() {
            input = Some(a.clone());
        }
    }
    let path_str = input.ok_or("usage: bobby cameras <scene.bobby> [--json]")?;
    let (src, base_dir) = read_script_arg(&path_str)?;
    let sc = eval_script_at(&src, base_dir.as_deref(), 0.0, 0, 0.0).map_err(|e| e.to_string())?;
    let cams = if sc.cameras.is_empty() {
        vec![sc.active_camera(None)]
    } else {
        sc.cameras.clone()
    };
    if as_json {
        let arr: Vec<json::Json> = cams
            .iter()
            .map(|c| {
                let mut o = json::Json::obj();
                o.insert("name", c.name.clone().into());
                o.insert("projection", if c.projection == scene::Projection::Orthographic { "orthographic" } else { "perspective" }.into());
                o.insert("pos", json::Json::arr(vec![c.pos.x.into(), c.pos.y.into(), c.pos.z.into()]));
                o.insert("target", json::Json::arr(vec![c.target.x.into(), c.target.y.into(), c.target.z.into()]));
                o.insert("fov", c.fov.into());
                o.insert("focal_length_mm", c.focal_length_mm().into());
                o.insert("ortho_scale", c.ortho_scale.into());
                o.insert("aperture", c.aperture.into());
                o
            })
            .collect();
        let mut root = json::Json::obj();
        root.insert("cameras", json::Json::arr(arr));
        println!("{}", root.to_string_pretty());
    } else {
        println!("Cameras in {} ({}):", path_str, cams.len());
        for c in &cams {
            let proj = if c.projection == scene::Projection::Orthographic {
                format!("ortho {:.3}m", c.ortho_scale)
            } else {
                format!("persp {:.1}mm (fov {:.1}°)", c.focal_length_mm(), c.fov)
            };
            println!(
                "  - {:<14} | {:<24} | pos [{:.3}, {:.3}, {:.3}] -> target [{:.3}, {:.3}, {:.3}]",
                c.name, proj, c.pos.x, c.pos.y, c.pos.z, c.target.x, c.target.y, c.target.z
            );
        }
    }
    Ok(())
}

fn cmd_measure(args: &[String]) -> Result<(), String> {
    let mut input: Option<String> = None;
    let mut as_json = false;
    let mut units: Option<String> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => as_json = true,
            "--units" => {
                i += 1;
                units = Some(args.get(i).ok_or("--units requires mm|cm|m|in")?.clone());
            }
            s if !s.starts_with('-') && input.is_none() => input = Some(s.to_string()),
            other => return Err(format!("unknown flag '{}'", other)),
        }
        i += 1;
    }

    let path_str = input.ok_or("usage: bobby measure <scene.bobby|cad_file> [--units mm|m|in] [--json]")?;
    let p = Path::new(&path_str);
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();

    let (scene, header_info) = if matches!(ext.as_str(), "step" | "stp" | "stl" | "obj" | "ply" | "3mf" | "dxf") {
        let res = import_cad_file(p, units.as_deref())?;
        let mut sc = scene::Scene::default();
        sc.parts = res.parts;
        sc.cad_features = res.features;
        (sc, format!("CAD File: {} ({}, source units: {}, entities: {})", p.display(), res.format, res.source_units, res.entity_count))
    } else {
        let (src, base_dir) = read_script_arg(&path_str)?;
        let sc = eval_script_at(&src, base_dir.as_deref(), 0.0, 0, 0.0).map_err(|e| e.to_string())?;
        (sc, format!("Scene: {}", p.display()))
    };

    let m = measure_scene_json(&scene);
    let chk = check_scene(&scene);
    if as_json {
        let mut out = m;
        out.insert("check", chk.to_json());
        println!("{}", out.to_string_pretty());
    } else {
        println!("{}", header_info);
        if let Some(arr) = m.get("overall_size_mm").and_then(|v| v.as_arr()) {
            println!(
                "Overall Envelope: {:.3} × {:.3} × {:.3} mm  ({:.4} × {:.4} × {:.4} in)",
                arr[0].as_f64().unwrap_or(0.0),
                arr[1].as_f64().unwrap_or(0.0),
                arr[2].as_f64().unwrap_or(0.0),
                arr[0].as_f64().unwrap_or(0.0) / 25.4,
                arr[1].as_f64().unwrap_or(0.0) / 25.4,
                arr[2].as_f64().unwrap_or(0.0) / 25.4,
            );
        }
        println!(
            "Total Volume: {:.3} cm³ | Surface Area: {:.2} cm² | Watertight: {}",
            m.get("total_volume_cm3").and_then(|v| v.as_f64()).unwrap_or(0.0),
            m.get("total_surface_area_cm2").and_then(|v| v.as_f64()).unwrap_or(0.0),
            if chk.ok { "YES" } else { "NO (see diagnostics)" }
        );
        if let Some(parts) = m.get("parts").and_then(|v| v.as_arr()) {
            for pt in parts {
                if pt.get("is_sheet").and_then(|v| v.as_bool()).unwrap_or(false) {
                    continue;
                }
                let name = pt.get("name").and_then(|v| v.as_str()).unwrap_or("part");
                let sz = pt.get("size_mm").and_then(|v| v.as_arr()).unwrap();
                let vol = pt.get("volume_cm3").and_then(|v| v.as_f64()).unwrap_or(0.0);
                let pla = pt.get("estimated_mass").and_then(|x| x.get("pla_g")).and_then(|v| v.as_f64()).unwrap_or(0.0);
                let al = pt.get("estimated_mass").and_then(|x| x.get("aluminum_g")).and_then(|v| v.as_f64()).unwrap_or(0.0);
                let st = pt.get("estimated_mass").and_then(|x| x.get("steel_g")).and_then(|v| v.as_f64()).unwrap_or(0.0);
                println!(
                    "\n  Part '{}': {:.3} × {:.3} × {:.3} mm | vol {:.3} cm³ | est. mass: {:.1}g PLA / {:.1}g Al / {:.1}g Steel",
                    name,
                    sz[0].as_f64().unwrap_or(0.0),
                    sz[1].as_f64().unwrap_or(0.0),
                    sz[2].as_f64().unwrap_or(0.0),
                    vol, pla, al, st
                );
                if let Some(feats) = pt.get("features").and_then(|v| v.as_arr()) {
                    for f in feats.iter().take(10) {
                        if let Some(lbl) = f.get("label").and_then(|v| v.as_str()) {
                            println!("    • {}", lbl);
                        }
                    }
                }
            }
        }
        // Also print analytical STEP/CAD features if present
        if !scene.cad_features.is_empty() {
            println!("\nAnalytical CAD Features ({}):", scene.cad_features.len());
            for f in scene.cad_features.iter().take(16) {
                println!(
                    "  • {}  @ [{:.2}, {:.2}, {:.2}] mm",
                    f.label,
                    f.center.x * 1000.0,
                    f.center.y * 1000.0,
                    f.center.z * 1000.0
                );
            }
        }
    }
    Ok(())
}

fn cmd_check(args: &[String]) -> Result<(), String> {
    let mut input: Option<String> = None;
    let mut as_json = false;
    let mut t = 0.0f64;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => as_json = true,
            "--t" => {
                i += 1;
                t = args.get(i).ok_or("--t requires a number")?.parse().map_err(|_| "invalid --t")?;
            }
            s if !s.starts_with('-') && input.is_none() => input = Some(s.to_string()),
            other => return Err(format!("unknown flag '{}'", other)),
        }
        i += 1;
    }

    let path_str = input.ok_or("usage: bobby check <scene.bobby> [--json]")?;
    let (src, base_dir) = read_script_arg(&path_str)?;
    let t0 = Instant::now();
    let scene = match eval_script_at(&src, base_dir.as_deref(), t, 0, t) {
        Ok(s) => s,
        Err(e) => {
            if as_json {
                let mut o = json::Json::obj();
                o.insert("ok", false.into());
                o.insert("error", e.message.clone().into());
                o.insert("line", e.line.into());
                o.insert("col", e.col.into());
                if let Some(ref sn) = e.snippet {
                    o.insert("snippet", sn.clone().into());
                }
                println!("{}", o.to_string_pretty());
                std::process::exit(1);
            }
            return Err(e.to_string());
        }
    };

    let report = check_scene(&scene);
    let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
    if as_json {
        let mut j = report.to_json();
        j.insert("check_ms", elapsed_ms.into());
        println!("{}", j.to_string_pretty());
    } else {
        print!("{}", report.format_human());
        println!("Checked in {:.2} ms", elapsed_ms);
    }
    if !report.ok {
        std::process::exit(2);
    }
    Ok(())
}

fn cmd_render(args: &[String]) -> Result<(), String> {
    let mut input: Option<String> = None;
    let mut output: Option<PathBuf> = None;
    let mut out_dir: Option<PathBuf> = None;
    let mut width: Option<usize> = None;
    let mut height: Option<usize> = None;
    let mut aspect_preset: Option<String> = None;
    let mut spp: Option<usize> = None;
    let mut bounces: Option<usize> = None;
    let mut exposure: Option<f64> = None;
    let mut no_denoise = false;
    let mut transparent = false;
    let mut premultiplied = false;
    let mut camera: Option<String> = None;
    let mut compare_cams: Option<Vec<String>> = None;
    let mut proj_override: Option<scene::Projection> = None;
    let mut ortho_scale_override: Option<f64> = None;
    let mut focal_length_override: Option<f64> = None;
    let mut crop_override: Option<[f64; 4]> = None;
    let mut t_val = 0.0f64;
    let mut frames_override: Option<usize> = None;
    let mut frame_range: Option<(usize, usize)> = None;
    let mut fps_override: Option<usize> = None;
    let mut render_mode = render::RenderMode::PathTrace;
    let mut style_cfg = render::RenderStyleConfig::default();
    let mut tri_cfg = trifx::TriFxConfig::default();
    let mut gear_cfg = gears::GearSystemConfig::default();
    let mut rot_var: Option<presets::RotationVariation> = None;
    let mut tiled = false;
    let mut tile_size = 256usize;
    let mut single_frame: Option<usize> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-o" | "--out" => {
                i += 1;
                output = Some(PathBuf::from(args.get(i).ok_or("-o requires a path")?));
            }
            "--out-dir" => {
                i += 1;
                out_dir = Some(PathBuf::from(args.get(i).ok_or("--out-dir requires a directory")?));
            }
            "--width" | "-w" => {
                i += 1;
                width = Some(args.get(i).ok_or("--width requires value")?.parse().map_err(|_| "invalid --width")?);
            }
            "--height" | "-h" => {
                i += 1;
                height = Some(args.get(i).ok_or("--height requires value")?.parse().map_err(|_| "invalid --height")?);
            }
            "--aspect" => {
                i += 1;
                aspect_preset = Some(args.get(i).ok_or("--aspect requires ratio (1:1, 16:9, 9:16, 4:3, 4:5)")?.clone());
            }
            "--spp" => {
                i += 1;
                spp = Some(args.get(i).ok_or("--spp requires value")?.parse().map_err(|_| "invalid --spp")?);
            }
            "--bounces" => {
                i += 1;
                bounces = Some(args.get(i).ok_or("--bounces requires value")?.parse().map_err(|_| "invalid --bounces")?);
            }
            "--exposure" => {
                i += 1;
                exposure = Some(args.get(i).ok_or("--exposure requires value")?.parse().map_err(|_| "invalid --exposure")?);
            }
            "--no-denoise" => no_denoise = true,
            "--transparent" | "--alpha" => transparent = true,
            "--premultiplied" => { transparent = true; premultiplied = true; }
            "--camera" => {
                i += 1;
                camera = Some(args.get(i).ok_or("--camera requires name")?.clone());
            }
            "--compare" => {
                i += 1;
                let s = args.get(i).ok_or("--compare requires comma-separated camera names")?;
                compare_cams = Some(s.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect());
            }
            "--projection" => {
                i += 1;
                let p = args.get(i).ok_or("--projection requires perspective|ortho")?.to_lowercase();
                proj_override = Some(if p.starts_with("ortho") { scene::Projection::Orthographic } else { scene::Projection::Perspective });
            }
            "--ortho-scale" => {
                i += 1;
                ortho_scale_override = Some(args.get(i).ok_or("--ortho-scale requires number")?.parse().map_err(|_| "invalid --ortho-scale")?);
            }
            "--focal-length" => {
                i += 1;
                focal_length_override = Some(args.get(i).ok_or("--focal-length requires mm")?.parse().map_err(|_| "invalid --focal-length")?);
            }
            "--crop" => {
                i += 1;
                let parts: Vec<f64> = args.get(i).ok_or("--crop requires x0,y0,x1,y1")?.split(',').filter_map(|v| v.trim().parse().ok()).collect();
                if parts.len() != 4 { return Err("--crop requires 4 numbers: x0,y0,x1,y1".into()); }
                crop_override = Some([parts[0], parts[1], parts[2], parts[3]]);
            }
            "--t" => {
                i += 1;
                t_val = args.get(i).ok_or("--t requires value")?.parse().map_err(|_| "invalid --t")?;
            }
            "--frames" => {
                i += 1;
                frames_override = Some(args.get(i).ok_or("--frames requires value")?.parse().map_err(|_| "invalid --frames")?);
            }
            "--range" => {
                i += 1;
                let rs = args.get(i).ok_or("--range requires start..end")?;
                let (a, b) = rs.split_once("..").ok_or("--range must be start..end (e.g. 0..12)")?;
                frame_range = Some((a.parse().map_err(|_| "invalid range start")?, b.parse().map_err(|_| "invalid range end")?));
            }
            "--fps" => {
                i += 1;
                fps_override = Some(args.get(i).ok_or("--fps requires value")?.parse().map_err(|_| "invalid --fps")?);
            }
            "--mode" => {
                i += 1;
                render_mode = render::RenderMode::from_str(args.get(i).ok_or("--mode requires pathtrace|shader|wireframe|xray")?);
            }
            "--shader-style" => {
                i += 1;
                style_cfg.shader_style = args.get(i).ok_or("--shader-style requires name")?.to_lowercase();
            }
            "--tri-preset" => {
                i += 1;
                tri_cfg.behavior = trifx::TriBehavior::from_str(args.get(i).ok_or("--tri-preset requires behavior")?);
                if tri_cfg.intensity <= 1e-6 { tri_cfg.intensity = 1.0; }
            }
            "--tri-intensity" => {
                i += 1;
                tri_cfg.intensity = args.get(i).ok_or("--tri-intensity requires number")?.parse().map_err(|_| "invalid --tri-intensity")?;
            }
            "--tri-seed" => {
                i += 1;
                tri_cfg.seed = args.get(i).ok_or("--tri-seed requires integer")?.parse().map_err(|_| "invalid --tri-seed")?;
            }
            "--tri-pct" => {
                i += 1;
                tri_cfg.pct = args.get(i).ok_or("--tri-pct requires 0..1")?.parse().map_err(|_| "invalid --tri-pct")?;
            }
            "--tri-spacing" => {
                i += 1;
                tri_cfg.spacing = args.get(i).ok_or("--tri-spacing requires meters")?.parse().map_err(|_| "invalid --tri-spacing")?;
            }
            "--tri-pivot" => {
                i += 1;
                tri_cfg.pivot = trifx::TriPivot::from_str(args.get(i).ok_or("--tri-pivot requires centroid|vertex|origin")?, math::Vec3::ZERO);
            }
            "--tri-part" => {
                i += 1;
                tri_cfg.target_part = Some(args.get(i).ok_or("--tri-part requires part name")?.clone());
            }
            "--gear-mode" => {
                i += 1;
                gear_cfg.mode = gears::GearTrainMode::from_str(args.get(i).ok_or("--gear-mode requires mode")?);
            }
            "--gear-scope" => {
                i += 1;
                gear_cfg.scope = gears::GearScope::from_str(args.get(i).ok_or("--gear-scope requires auto|parts12|triangles12")?);
            }
            "--gear-motion" => {
                i += 1;
                gear_cfg.motion_type = gears::GearMotionType::from_str(args.get(i).ok_or("--gear-motion requires continuous|oscillate|ratchet")?);
            }
            "--gear-speed" => {
                i += 1;
                gear_cfg.master_speed = args.get(i).ok_or("--gear-speed requires number")?.parse().map_err(|_| "invalid --gear-speed")?;
            }
            "--gear-range" => {
                i += 1;
                gear_cfg.range_deg = args.get(i).ok_or("--gear-range requires degrees")?.parse().map_err(|_| "invalid --gear-range")?;
            }
            "--rot-var" => {
                i += 1;
                let parts: Vec<f64> = args.get(i).ok_or("--rot-var requires x,y,z")?.split(',').filter_map(|v| v.trim().parse().ok()).collect();
                if parts.len() != 3 { return Err("--rot-var requires x,y,z degrees".into()); }
                let mut rv = presets::RotationVariation::default();
                rv.x_deg = parts[0]; rv.y_deg = parts[1]; rv.z_deg = parts[2];
                rot_var = Some(rv);
            }
            "--1080p" => { width = Some(1920); height = Some(1080); }
            "--1440p" => { width = Some(2560); height = Some(1440); }
            "--4k" => { width = Some(3840); height = Some(2160); tiled = true; }
            "--8k" => { width = Some(7680); height = Some(4320); tiled = true; }
            "--tiled" => tiled = true,
            "--tile-size" => {
                i += 1;
                tile_size = args.get(i).ok_or("--tile-size requires px")?.parse().map_err(|_| "invalid --tile-size")?;
            }
            "--frame" => {
                i += 1;
                single_frame = Some(args.get(i).ok_or("--frame requires index")?.parse().map_err(|_| "invalid --frame")?);
            }
            s if !s.starts_with('-') && input.is_none() => input = Some(s.to_string()),
            other => return Err(format!("unknown flag '{}'", other)),
        }
        i += 1;
    }

    let path_str = input.ok_or("usage: bobby render <scene.bobby> -o <out.png|out.exr|out.gif|out.mp4|out.mov>")?;
    let out_path = if let Some(ref d) = out_dir {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        if let Some(ref o) = output { d.join(o.file_name().unwrap_or_default()) } else { d.join("render.png") }
    } else {
        output.unwrap_or_else(|| PathBuf::from("render.png"))
    };
    let (src, base_dir) = read_script_arg(&path_str)?;

    let ext = out_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("png")
        .to_lowercase();

    let mut scene0 = eval_script_at(&src, base_dir.as_deref(), t_val, 0, t_val)
        .map_err(|e| e.to_string())?;
    if let Some(ref rv) = rot_var {
        presets::apply_rotation_variation(&mut scene0, tri_cfg.target_part.as_deref(), rv, t_val);
    }
    if gear_cfg.is_active() {
        gears::apply_gear_system(&mut scene0, &gear_cfg, t_val);
    }
    if tri_cfg.is_active() {
        trifx::apply_tri_fx_to_scene(&mut scene0, &tri_cfg, t_val);
    }
    let frames = if single_frame.is_some() {
        1
    } else {
        frames_override.unwrap_or_else(|| {
            if ext == "gif" || ext == "mp4" || ext == "webm" || ext == "mov" || frame_range.is_some() {
                scene0.settings.frames.max(24)
            } else {
                1
            }
        })
    };
    let fps = fps_override.unwrap_or(scene0.settings.fps);

    let apply_opts = |sc: &scene::Scene, cam_sel: Option<&str>, cur_t: f64| -> RenderOptions {
        let mut opts = RenderOptions::from_scene(sc);
        if let Some(ref ar) = aspect_preset {
            match ar.as_str() {
                "16:9" | "landscape" => { opts.width = 1280; opts.height = 720; }
                "9:16" | "portrait" => { opts.width = 720; opts.height = 1280; }
                "1:1" | "square" => { opts.width = 800; opts.height = 800; }
                "4:5" => { opts.width = 800; opts.height = 1000; }
                "4:3" => { opts.width = 960; opts.height = 720; }
                _ => {}
            }
        }
        if let Some(w) = width { opts.width = w; }
        if let Some(h) = height { opts.height = h; }
        if let Some(s) = spp { opts.spp = s; }
        if let Some(b) = bounces { opts.max_bounces = b; }
        if let Some(e) = exposure { opts.exposure = e; }
        if no_denoise { opts.denoise = false; }
        if transparent { opts.transparent = true; }
        if premultiplied { opts.premultiplied = true; }
        opts.render_mode = render_mode;
        opts.style = style_cfg.clone();
        opts.anim_t = cur_t;
        opts.tiled = tiled || opts.width > 2560 || opts.height > 2560;
        opts.tile_size = tile_size;
        opts.camera_name = cam_sel.map(|s| s.to_string()).or_else(|| camera.clone());
        if proj_override.is_some() || ortho_scale_override.is_some() || focal_length_override.is_some() || crop_override.is_some() {
            let mut c = sc.active_camera(opts.camera_name.as_deref());
            if let Some(p) = proj_override { c.projection = p; }
            if let Some(os) = ortho_scale_override { c.ortho_scale = os; }
            if let Some(fl) = focal_length_override { c.set_focal_length_mm(fl); }
            if let Some(cr) = crop_override { c.crop = cr; }
            opts.camera_override = Some(c);
        }
        opts
    };

    // Multi-camera comparison mode (`--compare main,top,iso`)
    if let Some(ref cam_list) = compare_cams {
        let dir = out_dir.unwrap_or_else(|| out_path.parent().unwrap_or_else(|| Path::new(".")).to_path_buf());
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        for cname in cam_list {
            let opts = apply_opts(&scene0, Some(cname), t_val);
            let (img, stats) = render_scene(&scene0, &opts);
            let fp = dir.join(format!("view_{}.png", cname));
            img.save_png(&fp)?;
            eprintln!("Compare view '{}' [{}] ({}x{} @ {} spp) in {:.0} ms -> {}", cname, opts.render_mode.as_str(), stats.width, stats.height, stats.spp, stats.elapsed_ms, fp.display());
        }
        return Ok(());
    }

    if frames <= 1 && ext != "gif" && ext != "mp4" && ext != "webm" && ext != "mov" {
        let cur_t = if let Some(sf) = single_frame {
            sf as f64 / scene0.settings.frames.max(24) as f64
        } else {
            t_val
        };
        if single_frame.is_some() {
            let mut sc = eval_script_at(&src, base_dir.as_deref(), cur_t, single_frame.unwrap(), cur_t).map_err(|e| e.to_string())?;
            if let Some(ref rv) = rot_var {
                presets::apply_rotation_variation(&mut sc, tri_cfg.target_part.as_deref(), rv, cur_t);
            }
            if gear_cfg.is_active() {
                gears::apply_gear_system(&mut sc, &gear_cfg, cur_t);
            }
            if tri_cfg.is_active() {
                trifx::apply_tri_fx_to_scene(&mut sc, &tri_cfg, cur_t);
            }
            scene0 = sc;
        }
        let report = check_scene(&scene0);
        if !report.diagnostics.is_empty() {
            for d in &report.diagnostics {
                eprintln!("[{}] {}: {}", d.severity.as_str().to_uppercase(), d.code, d.message);
            }
        }
        let opts = apply_opts(&scene0, None, cur_t);
        if ext == "exr" {
            let (_img, hdr, stats) = render_scene_hdr(&scene0, &opts);
            save_exr(&hdr, stats.width, stats.height, &out_path)?;
            eprintln!(
                "Rendered HDR EXR [{}] {}x{} @ {} spp ({} tris) in {:.1} ms -> {}",
                opts.render_mode.as_str(), stats.width, stats.height, stats.spp, stats.triangles, stats.elapsed_ms, out_path.display()
            );
            return Ok(());
        }
        let (img, stats) = if opts.tiled {
            let cancel = std::sync::atomic::AtomicBool::new(false);
            let pause = std::sync::atomic::AtomicBool::new(false);
            let res = render::render_scene_progressive(&scene0, &opts, &cancel, &pause, |_, pct, _| {
                eprint!("\r  tiled render {:.0}%...", pct * 100.0);
            }).ok_or("render cancelled")?;
            eprintln!();
            (res.0, res.2)
        } else {
            render_scene(&scene0, &opts)
        };
        match ext.as_str() {
            "ppm" => img.save_ppm(&out_path)?,
            _ => img.save_png(&out_path)?,
        }
        eprintln!(
            "Rendered [{}] {}x{} @ {} spp ({} tris, tiled={}, denoised={}) in {:.1} ms -> {}",
            opts.render_mode.as_str(),
            stats.width,
            stats.height,
            stats.spp,
            stats.triangles,
            opts.tiled,
            stats.denoised,
            stats.elapsed_ms,
            out_path.display()
        );
        return Ok(());
    }

    // Multi-frame animation (supports --range start..end subset)
    let (f_start, f_end) = frame_range.unwrap_or((0, frames));
    let f_end = f_end.min(frames);
    let t_start = Instant::now();
    let mut rendered_frames = Vec::with_capacity(f_end.saturating_sub(f_start));
    for f in f_start..f_end {
        let t = f as f64 / frames as f64;
        let time = f as f64 / fps.max(1) as f64;
        let mut sc = eval_script_at(&src, base_dir.as_deref(), t, f, time)
            .map_err(|e| e.to_string())?;
        if let Some(ref rv) = rot_var {
            presets::apply_rotation_variation(&mut sc, tri_cfg.target_part.as_deref(), rv, t);
        }
        if gear_cfg.is_active() {
            gears::apply_gear_system(&mut sc, &gear_cfg, t);
        }
        if tri_cfg.is_active() {
            trifx::apply_tri_fx_to_scene(&mut sc, &tri_cfg, t);
        }
        let opts = apply_opts(&sc, None, t);
        let (img, stats) = render_scene(&sc, &opts);
        eprintln!(
            "  frame {}/{} (t={:.3}) — {:.0} ms",
            f + 1,
            frames,
            t,
            stats.elapsed_ms
        );
        rendered_frames.push(img);
    }

    match ext.as_str() {
        "gif" => {
            save_gif(&rendered_frames, fps, &out_path)?;
        }
        "mp4" | "webm" | "mov" => {
            let tmp_dir = std::env::temp_dir().join(format!("bobby_anim_{}", std::process::id()));
            std::fs::create_dir_all(&tmp_dir).map_err(|e| e.to_string())?;
            for (i, img) in rendered_frames.iter().enumerate() {
                let fp = tmp_dir.join(format!("frame_{:04}.png", i));
                img.save_png(&fp)?;
            }
            let pattern = tmp_dir.join("frame_%04d.png");
            let use_alpha = transparent || scene0.settings.transparent;
            let mut cmd = Command::new("ffmpeg");
            cmd.args(["-y", "-framerate", &fps.to_string(), "-i", pattern.to_str().unwrap_or("")]);
            if ext == "mov" && use_alpha {
                // Apple ProRes 4444 with native Alpha channel (After Effects, Resolume, macOS)
                cmd.args(["-c:v", "prores_ks", "-profile:v", "4444", "-pix_fmt", "yuva444p10le"]);
            } else if ext == "webm" && use_alpha {
                // WebM VP9 with Alpha channel (browsers, OBS, TouchDesigner)
                cmd.args(["-c:v", "libvpx-vp9", "-pix_fmt", "yuva420p", "-b:v", "0", "-crf", "22", "-auto-alt-ref", "0"]);
            } else {
                cmd.args(["-pix_fmt", "yuv420p", "-crf", "18"]);
            }
            cmd.arg(out_path.to_str().unwrap_or(""));
            let status = cmd
                .status()
                .map_err(|e| format!("failed to invoke ffmpeg for .{}: {} (hint: use .gif or PNG sequence for zero-dependency animations)", ext, e))?;
            let _ = std::fs::remove_dir_all(&tmp_dir);
            if !status.success() {
                return Err("ffmpeg failed to encode video".into());
            }
        }
        _ => {
            // Save numbered PNG sequence: stem_0000.png ...
            let stem = out_path.file_stem().and_then(|s| s.to_str()).unwrap_or("frame");
            let parent = out_path.parent().unwrap_or_else(|| Path::new("."));
            for (i, img) in rendered_frames.iter().enumerate() {
                let fp = parent.join(format!("{}_{:04}.png", stem, i));
                img.save_png(&fp)?;
            }
        }
    }
    eprintln!(
        "Animated {} frames @ {} fps in {:.2} s -> {}",
        frames,
        fps,
        t_start.elapsed().as_secs_f64(),
        out_path.display()
    );
    Ok(())
}

fn cmd_export(args: &[String]) -> Result<(), String> {
    let mut input: Option<String> = None;
    let mut output: Option<PathBuf> = None;
    let mut scale = 1.0f64;
    let mut t = 0.0f64;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-o" | "--out" => {
                i += 1;
                output = Some(PathBuf::from(args.get(i).ok_or("-o requires a path")?));
            }
            "--scale" => {
                i += 1;
                scale = args.get(i).ok_or("--scale requires number")?.parse().map_err(|_| "invalid --scale")?;
            }
            "--t" => {
                i += 1;
                t = args.get(i).ok_or("--t requires number")?.parse().map_err(|_| "invalid --t")?;
            }
            s if !s.starts_with('-') && input.is_none() => input = Some(s.to_string()),
            other => return Err(format!("unknown flag '{}'", other)),
        }
        i += 1;
    }

    let path_str = input.ok_or("usage: bobby export <scene.bobby> -o <out.glb|out.stl|out.obj|out.3mf>")?;
    let out_path = output.ok_or("missing -o <output path>")?;
    let (src, base_dir) = read_script_arg(&path_str)?;
    let scene = eval_script_at(&src, base_dir.as_deref(), t, 0, t).map_err(|e| e.to_string())?;
    let report = check_scene(&scene);
    for d in &report.diagnostics {
        eprintln!("[{}] {}: {}", d.severity.as_str().to_uppercase(), d.code, d.message);
    }
    export_scene(&scene, &out_path, scale)?;
    eprintln!(
        "Exported {} parts ({} tris) -> {}",
        scene.parts.len(),
        report.total_triangles,
        out_path.display()
    );
    Ok(())
}

fn cmd_preview(args: &[String]) -> Result<(), String> {
    let mut input: Option<PathBuf> = None;
    let mut port = 8080u16;
    let mut host = "127.0.0.1".to_string();
    let mut width = 640usize;
    let mut height = 480usize;
    let mut spp = 24usize;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--port" | "-p" => {
                i += 1;
                port = args.get(i).ok_or("--port requires number")?.parse().map_err(|_| "invalid --port")?;
            }
            "--host" => {
                i += 1;
                host = args.get(i).ok_or("--host requires value")?.clone();
            }
            "--width" => {
                i += 1;
                width = args.get(i).ok_or("--width requires value")?.parse().map_err(|_| "invalid --width")?;
            }
            "--height" => {
                i += 1;
                height = args.get(i).ok_or("--height requires value")?.parse().map_err(|_| "invalid --height")?;
            }
            "--spp" => {
                i += 1;
                spp = args.get(i).ok_or("--spp requires value")?.parse().map_err(|_| "invalid --spp")?;
            }
            s if !s.starts_with('-') && input.is_none() => input = Some(PathBuf::from(s)),
            other => return Err(format!("unknown flag '{}'", other)),
        }
        i += 1;
    }

    let watch_file = Some(input.ok_or("usage: bobby preview <scene.bobby> [--port 8080]")?);
    run_server(ServerConfig {
        host,
        port,
        watch_file,
        default_width: width,
        default_height: height,
        default_spp: spp,
    })
}

fn cmd_serve(args: &[String]) -> Result<(), String> {
    let mut port = 8080u16;
    let mut host = "127.0.0.1".to_string();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--port" | "-p" => {
                i += 1;
                port = args.get(i).ok_or("--port requires number")?.parse().map_err(|_| "invalid --port")?;
            }
            "--host" => {
                i += 1;
                host = args.get(i).ok_or("--host requires value")?.clone();
            }
            other => return Err(format!("unknown flag '{}'", other)),
        }
        i += 1;
    }
    run_server(ServerConfig {
        host,
        port,
        watch_file: None,
        default_width: 640,
        default_height: 480,
        default_spp: 24,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::export::{encode_3mf, encode_glb, encode_stl};
    use crate::image::encode_gif;

    #[test]
    fn primitives_and_csg_are_watertight() {
        let src = r#"
            part b = box(0.2, 0.2, 0.2, bevel=0.01) | ground()
            part s = sphere(0.08) | move(0.35, 0, 0.08)
            part c = cylinder(0.06, 0.16) | move(-0.35, 0, 0.08)
            part cut_block = box(0.18, 0.18, 0.10) | cut(cylinder(0.04, 0.14)) | move(0, 0.35, 0.05)
            part fused = box(0.12, 0.12, 0.12) | union(sphere(0.07) | move(0, 0, 0.06)) | move(0, -0.35, 0.06)
        "#;
        let scene = eval_script_at(src, None, 0.0, 0, 0.0).expect("script parses");
        let rep = check_scene(&scene);
        assert!(rep.ok, "expected valid scene, got: {}", rep.format_human());
        for p in &rep.parts {
            assert!(p.is_watertight, "part {} not watertight (boundary={})", p.name, p.boundary_edges);
            assert!(p.signed_volume > 0.0, "part {} negative volume", p.name);
        }
    }

    #[test]
    fn bracket_cuts_are_watertight_and_repeatable() {
        let src = include_str!("../examples/mechanical_part.bobby");
        // Finer bolt holes also exercise tiny, valid faces near the cutting planes.
        let finer = src.replace("segs=24", "segs=48");
        for script in [src, finer.as_str()] {
            let scene = eval_script_at(script, None, 0.0, 0, 0.0).unwrap();
            let report = check_scene(&scene);
            let bracket = report.parts.iter().find(|p| p.name == "bracket").unwrap();
            assert!(bracket.is_watertight, "{}", report.format_human());
            assert_eq!(bracket.degenerate_triangles, 0);
            // Keep the bore and bolt holes, not just a closed exterior.
            assert!((bracket.signed_volume * 1e6 - 337.1).abs() < 0.1);
            let repeat = eval_script_at(script, None, 0.0, 0, 0.0).unwrap();
            assert!(encode_stl(&scene, 1000.0) == encode_stl(&repeat, 1000.0));
        }
    }

    #[test]
    fn validator_distinguishes_small_faces_from_collinear_faces() {
        use crate::math::Vec3;
        let mut scene = eval_script_at("part sheet = plane(1, 1)", None, 0.0, 0, 0.0).unwrap();
        let mesh = &mut scene.parts[0].mesh;
        mesh.verts = vec![Vec3::ZERO, Vec3::X * 5e-6, Vec3::Y * 5e-6, Vec3::X * 10e-6];
        mesh.tris = vec![[0, 1, 2], [0, 1, 3]];
        assert_eq!(check_scene(&scene).parts[0].degenerate_triangles, 1);
        scene.parts[0].mesh.weld(5e-7);
        assert_eq!(scene.parts[0].mesh.tris, vec![[0, 1, 2]]);
    }

    #[test]
    fn validator_catches_open_mesh_near_touch_and_floating() {
        let src = r#"
            part open_box = mesh(
                verts=[[0,0,0],[0.1,0,0],[0.1,0.1,0],[0,0.1,0],[0,0,0.1]],
                faces=[[0,1,2],[0,2,3],[0,1,4]]
            )
            part a = box(0.1, 0.1, 0.1) | ground() | move(0.3, 0, 0)
            part b = box(0.1, 0.1, 0.1) | ground() | move(0.402, 0, 0)
            part hover = sphere(0.04) | move(-0.3, 0, 0.045)
        "#;
        let scene = eval_script_at(src, None, 0.0, 0, 0.0).expect("script parses");
        let rep = check_scene(&scene);
        assert!(!rep.ok);
        let codes: Vec<&str> = rep.diagnostics.iter().map(|d| d.code).collect();
        assert!(codes.contains(&"not_watertight"), "expected not_watertight in {:?}", codes);
        assert!(codes.contains(&"parts_near_touch"), "expected parts_near_touch in {:?}", codes);
        assert!(codes.contains(&"part_floating"), "expected part_floating in {:?}", codes);
    }

    #[test]
    fn render_and_exports_succeed() {
        let src = r#"
            env studio()
            light area(pos=[0.6,-0.7,0.9], target=[0,0,0.1], size=[0.4,0.4], power=30)
            camera(pos=[0.4,-0.6,0.3], target=[0,0,0.1], fov=40, aperture=0.005)
            part floor = plane(2, 2) | matte
            part orb = sphere(0.08, segs=20) | ground() | glass
            part ring = torus(0.11, 0.02, segs=20, tube_segs=12) | move(0, 0, 0.08) | gold
        "#;
        let scene = eval_script_at(src, None, 0.0, 0, 0.0).unwrap();
        let mut opts = RenderOptions::from_scene(&scene);
        opts.width = 64;
        opts.height = 48;
        opts.spp = 4;
        let (img, _) = render_scene(&scene, &opts);
        let png = img.encode_png();
        assert_eq!(&png[0..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
        let gif = encode_gif(&[img.clone(), img], 12).unwrap();
        assert_eq!(&gif[0..6], b"GIF89a");
        let glb = encode_glb(&scene, 1.0);
        assert_eq!(&glb[0..4], b"glTF");
        let stl = encode_stl(&scene, 1.0);
        assert!(stl.len() > 84);
        let tmf = encode_3mf(&scene, 1.0);
        assert_eq!(&tmf[0..4], b"PK\x03\x04");
    }
}
