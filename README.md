# JackJester

**JackJester** is a standalone, zero-dependency 3D modeling, CAD metrology, generative motion-graphics, VJ/projection-mapping, and rendering studio built in pure Rust (`std` only) with a native Apple Silicon (macOS M1 ARM64) desktop app, real-time WebGL2 viewport, CLI, HTTP API, and built-in MCP server for AI assistants.

It combines the precision of scriptable CAD & path tracing with the creative speed of motion-graphics tools like After Effects and Resolume Arena — including **2D-image-to-3D extrusion**, **10-mode mechanical anchor rotation**, **sacred geometry & liquid simulation**, **31 Resolume-style beat-reactive envelope curves with BPM & cloner targeting**, and **DXV 3 with Alpha / ProRes 4444** video export.

---

## Key Highlights

- **Zero external Rust dependencies**: Compiles with standard `rustc`/`cargo` into a single native Apple Silicon binary (`target/release/bobby`, ~2.7 MB) and native desktop wrapper (`JackJester.app`).
- **Four Render Modes**: Real-time **Shader**, anti-aliased **Wireframe** (wire-only alpha or solid overlay, see-through back edges), **X-Ray** (with seamless envelope presets), and multithreaded **CPU Path Tracing** (GGX PBR, glass refraction, Beer-Lambert absorption, clearcoat, depth of field, ACES filmic tone mapping, and À-Trous denoiser).
- **VJ & Projection-Mapping Ready**: Export seamless looping **Resolume DXV 3 with Alpha** (`DXD3` built-in), **MOV ProRes 422 / 4444 / 4444 XQ**, **MP4 H.264 / H.265**, **WebM VP9 / AV1**, **PNG / EXR sequences**, and pure-Rust **GIF** up to **4K / 5K / 8K**.
- **Built for AI Assistants**: Plain-text `.bobby` scene scripts, instant geometry diagnostics (`check`), HTTP/JSON API (`serve`), and a built-in Model Context Protocol server (`mcp`).

---

## 1. Requirements & Installation (macOS Apple Silicon M1)

### Prerequisites
- **macOS on Apple Silicon** (M1/M2/M3/M4; works on Intel too)
- **Rust toolchain**: install via [rustup.rs](https://rustup.rs/) if you don't have `cargo`
- **Xcode Command Line Tools**: `xcode-select --install`
- **Optional — `ffmpeg`**: `brew install ffmpeg` (only needed for `MOV`, `MP4`, and `WebM` encoding; `PNG`, `EXR`, `GIF`, and `DXV 3 with Alpha` work natively)

### Clone & Build

```bash
git clone https://github.com/zhonkvision/jackjester.git
cd jackjester

# Build the release binary AND the native macOS JackJester.app bundle
DEVELOPER_DIR=/Library/Developer/CommandLineTools make app
```

> **Tip:** If you have already accepted the Xcode license, plain `make app` works without the `DEVELOPER_DIR=` prefix.

### Launch JackJester

- **Option A — Native macOS Desktop App:**
  ```bash
  open JackJester.app
  ```
- **Option B — Browser Studio (auto-reloads when you edit the script):**
  ```bash
  ./target/release/bobby preview examples/jacker_v1_1_top12.bobby --port 8080
  ```
  Then open [http://127.0.0.1:8080](http://127.0.0.1:8080) in Chrome, Safari, or Arc.

---

## 2. Studio Workspace Tour

The JackJester interface uses a compact dark **purple-red-black** creative workstation layout with a live WebGL2 viewport, top toolbar, left hierarchy/assets dock, bottom timeline/script/diagnostics dock, and a tabbed right control dock:

| Right-Dock Tab | What It Does |
| :--- | :--- |
| **`Anim`** | Per-object animation delay system (sequential, group-12, radial, spiral, directional, seeded random) and multi-system 3D particle manager. |
| **`♪ Pulse`** | Beat-reactive pulse engine with **31 Resolume-style envelope curves**, live waveform canvas, ADSR shaping, **BPM & Tempo controls**, **Cloner / Layer & `#1..#N` instance targeting**, live mic/audio file beat detection, `⚡ Tap Beat`, and `● Rec` keyframe recording. |
| **`Geo`** | Circular & architectural shape generator, sculpted multi-layer 3D extrusion/carving, and radial/mirror/asymmetric symmetry controls. |
| **`Img→3D`** | Import **SVG, PNG, JPG, or WebP** artwork → auto-detect silhouettes & holes → refine contours with interactive anchor points → extrude into clean manifold 3D geometry → replace scene shape or save preset. |
| **`UV/Mat`** | Dynamic procedural 3D materials, 4-layer blending, and animated UV mapping (planar, cylindrical, spherical, triplanar, radial/polar, fractal, scroll/warp/displace). |
| **`Sacred`** | Mathematically generated sacred geometry library (Flower of Life, Metatron's Cube, Sri Yantra, Vesica Piscis, Fibonacci Spirals, Platonic Solids, Penrose Tiling, Fractals, L-Systems). |
| **`Light`** | Dynamic lighting with animated pattern projections, sacred-geometry light masks, volumetric beams, animated shadows, and Fresnel edge glow. |
| **`Liquid`** | Procedural liquid simulation (flow, swirl, viscosity, gravity, turbulence) and organic morphing between geometric structures. |
| **`Echo/FX`** | Timeline-driven Echo, stackable effect chain, Cloner (radial/linear/circular/grid), Wobble, Twist, Wave, Displacement, Explode/Assemble, Pulse, Morph, and Trail effects. |
| **`Props`** | Selected object geometry properties, transforms, materials, and CAD metrology (dimensions, volume, surface area, clearances). |
| **`Style`** | Configure **Shader** presets (`hologram`, `plasma`, `cyber_grid`, `iridescent`, `noise_warp`, `neon_pulse`), **Wireframe** (thickness, density, vertices, see-through, overlay mode), and **X-Ray** (envelope presets: `soft_fade`, `sequential_scan`, `cascading_xray`, `continuous_pulse`). |
| **`Rot`** | Precision formula-based rotation controller (`RPM`, `deg/s`, auto frame count, deterministic seeded variations, seamless loops). |
| **`Mech`** | **10-mode mechanical anchor rotation** (`Gear`, `Counter`, `Orbit`, `Radial`, `Pendulum`, `Oscillating`, `Sequential`, `Chain`, `Harmonic`, `Planetary`, plus `Jacker Iris`) around individual centroid pivots. |
| **`View`** | Multi-camera manager, active viewport switching, perspective/orthographic mode, aspect ratio, focal length, and **`Top` / `Side` / `Perspective`** view buttons. |
| **`✦ Halluc`** | **Hallucinate Mode** — mathematically controlled generative exploration across 0D–11D concepts with intensity, chaos, mutation, and seamless looping. |

**Top Toolbar Quick Controls:**
- **Viewport Mode**: `Shader` · `Wireframe` · `X-Ray` · `Path Trace`
- **View Angle (Viewport HUD)**: `Top` · `Side` · `Persp` (derived from the active camera)
- **Alpha Toggle**: `Alpha` / `Straight` or `Premultiplied` for transparent RGBA compositing
- **Render Queue**: `Video / Queue` opens high-res export (1080p–8K, DXV 3 Alpha, MOV ProRes, MP4, WebM, PNG/EXR sequences) with live camera preview and pause/resume/retry controls.

---

## 3. Step-by-Step Workflows

### A. Turn a 2D Logo or Artwork into Animated 3D Geometry (`Img→3D`)
1. Open the **`Img→3D`** tab in the right dock.
2. Upload an **SVG, PNG, JPG, or WebP** file (or pick a built-in artwork from `imports/`).
3. Adjust threshold/smoothing to detect clean outer silhouettes and inner holes; optionally drag anchor points in the SVG contour preview.
4. Set slim or sculptural **Extrusion Depth** and **Bevel**.
5. Click **Replace Shape** (or save as a reusable preset). Your artwork immediately inherits all cloners, Echo, mechanical rotation, materials, and beat-reactive effects.

### B. Set Up Beat-Reactive Pulse with BPM & Cloner Targeting (`♪ Pulse`)
1. Open the **`♪ Pulse`** tab and enable **Beat Pulse** (or click any of the **31 Resolume-style curve cards**, such as `4 To The Floor`, `ADSR`, `Bungee`, `Wop Wop`, or `Tangga 4 step`).
2. Choose a **Beat Source**:
   - **`Sequence (Seamless)`** — mathematically loops cleanly with the timeline.
   - **`Manual / Tap`** — runs the selected curve at your explicit **BPM** (`Auto @ BPM` for continuous playback, or uncheck for one-shot trigger on `⚡ Tap Beat`).
   - **`Live Mic`** / **`Audio File`** — real-time Web Audio bass-onset beat detection (adjust `Sensitivity` and `Threshold`).
   - **`Recorded Keyframes`** — arm `● Rec`, tap or play audio to drop beat markers on the timeline, and render frame-accurately later.
3. Under **`BPM & Tempo`**, set **BPM** (`20–300` or quick chips `90`, `120`, `128`, `140`) and **Beats** per curve cycle (`1b`, `2b`, `4b`, `8b`).
4. Under **`React Target (Cloner / Layer)`**, choose **`All Layers`**, **`Cloner Only`** (auto-enables Cloner if off), **`Echo Only`**, **`Stacked Echoes Only`**, **`Trails Only`**, **`Base Geometry Only`**, or **`Custom Layers…`**.
5. Pick exact instances using quick chips (**`All`**, **`Odd`**, **`Even`**, **`1st ½`**, **`2nd ½`**) or toggle individual chips (**`#1`**, **`#2`**, **`#3`**, …).
6. Click **`Sync X-Ray`** to turn on **Beat Pulse + Echo + Wireframe X-Ray** in one click, or click **`Reset`** to return cleanly to defaults.

### C. Export Transparent Video for Resolume Arena (DXV 3 Alpha / ProRes 4444)
1. Click **`Video / Queue`** in the top toolbar.
2. Select your **Camera**, **View Angle** (`Top`, `Side`, or `Perspective`), and **Projection** (`Perspective` or `Orthographic`). Click **Preview** to check framing.
3. Choose **Render Mode** (`Path Trace`, `Shader`, `Wireframe`, or `X-Ray`), **Resolution** (`1080p`, `2K`, `4K`, `5K`, `8K`, or custom), **FPS**, and **Frames / Duration**.
4. Select output format:
   - **Resolume VJ**: `DXV` → `dxv_hq_alpha` (DXV 3 with Alpha, straight alpha, clean edges — no black background halos!)
   - **Compositing**: `MOV` → `prores_4444` or `PNG Sequence` / `EXR Sequence`
   - **Web / Sharing**: `MP4` → `h264` / `h265` (uses Apple Silicon VideoToolbox when enabled) or `WebM` → `vp9`
5. Enable **Alpha** and **Seamless Loop**, then click **`▶ Add to Render Queue`**. Exports run in the background while you keep editing.

### D. Write a Plain-Text Scene Script (`.bobby`)
Open the **Script Editor** tab (bottom dock) or edit any `.bobby` file in `examples/` and save — JackJester live-reloads automatically:

```python
# Minimal JackJester scene (Z-up, right-handed, meters)
mat chrome = mat(color="#e6eaf0", metallic=1.0, roughness=0.12)
mat glass  = mat(color="#d8f3ff", transmission=1.0, ior=1.48, roughness=0.04)

part core = sphere(0.65) | move(0, 0, 0.9) | mat(chrome)
part ring = torus(1.35, 0.08) | rot(25, 0, t * 360) | move(0, 0, 0.9) | mat(glass)
part floor = plane(10, 10) | mat(color="#14141b", roughness=0.6)

camera main(pos=[4.2, -4.8, 3.0], target=[0, 0, 0.9], fov=38)
light area(pos=[3.5, -2.0, 4.5], target=[0, 0, 0.9], size=[2.5, 2.5], power=140)
env studio(intensity=0.8)
render(width=1280, height=720, spp=48, bounces=8, denoise=true)
animate(frames=60, fps=30)
```

---

## 4. CLI Command Cheat Sheet

Run `./target/release/bobby <command>` (or install globally via `make install` to run `bobby` from anywhere):

```bash
# Print full scene scripting reference
./target/release/bobby spec

# Instant geometry & spatial diagnostics (text or JSON)
./target/release/bobby check examples/studio_still_life.bobby
./target/release/bobby check examples/broken_checks.bobby --json

# CAD / mesh metrology (mm, m, or in)
./target/release/bobby measure examples/precision_flange.step --units mm --json

# Render a still image (PathTrace, Shader, Wireframe, or X-Ray)
./target/release/bobby render examples/studio_still_life.bobby -o studio.png
./target/release/bobby render examples/jacker_v1_1_top12.bobby --mode wireframe --transparent -o wire.png

# Render a seamless animated GIF (zero external dependencies)
./target/release/bobby render examples/turntable.bobby -o turntable.gif

# Inspect video encoder capabilities & render video
./target/release/bobby video capabilities
./target/release/bobby video render examples/jacker_v1_1_top12.bobby --format dxv --codec dxv_hq_alpha --fps 30 -o loop.mov

# Export 3D files for Blender, game engines, or 3D printing
./target/release/bobby export examples/mechanical_part.bobby -o bracket.glb
./target/release/bobby export examples/mechanical_part.bobby -o bracket.stl --scale 1000
./target/release/bobby export examples/mechanical_part.bobby -o bracket.3mf
./target/release/bobby export examples/mechanical_part.bobby -o bracket.obj

# Launch interactive live preview studio
./target/release/bobby preview examples/jacker_v1_1_top12.bobby --port 8080

# Start HTTP/JSON API server
./target/release/bobby serve --port 8080

# Start MCP JSON-RPC 2.0 server over stdio
./target/release/bobby mcp
```

---

## 5. AI Agent Integration (MCP & HTTP API)

### MCP Server (`stdio`)
Add JackJester to **Claude Desktop**, **Cursor**, or **Antigravity** MCP settings:

```json
{
  "mcpServers": {
    "jackjester": {
      "command": "/path/to/jackjester/target/release/bobby",
      "args": ["mcp"]
    }
  }
}
```

The server keeps the `bobby_*` prefix for compatibility. Use `tools/list` to discover the tools and their input schemas in your build.

| Task | MCP tools |
| --- | --- |
| Read the scene syntax, validate geometry and inspect dimensions | `bobby_spec`, `bobby_check`, `bobby_autofix`, `bobby_measure` |
| Build geometry | `bobby_geometry_architect`, `bobby_parametric_geometry`, `bobby_image_to_3d`, `bobby_hallucinate` |
| Manage presets, materials and effects | `bobby_presets`, `bobby_dynamic_material`, `bobby_fx`, `bobby_trifx` |
| Control motion | `bobby_rotation_variations`, `bobby_precision_rotation`, `bobby_gears` |
| List cameras and compare views | `bobby_cameras`, `bobby_compare_views` |
| Render and export | `bobby_render`, `bobby_render_video`, `bobby_animate`, `bobby_export` |

### Local HTTP API (`bobby serve --port 8080`)
- `GET /api/state` · `GET /api/version` · `GET /spec`
- `POST /check` — validate watertightness, gaps, normals, overlaps, floating parts
- `POST /render` — render stills in `pathtrace`, `shader`, `wireframe`, or `xray` mode (supports `camera_view`, `style`, `fx_stack`, `beat_pulse`, `transparent`)
- `POST /export` — export `.glb`, `.stl`, `.obj`, `.3mf`, `.ply`, `.usda`, `.usdz`
- `POST /api/jobs` — enqueue, pause, resume, retry or cancel background video render jobs
- `GET /api/jobs` — list jobs or inspect one with `?id=<job-id>`
- `POST /api/image_to_3d/*` — extract contours/holes and extrude 2D artwork into editable 3D meshes

---

## 6. Running Tests & Project Structure

```bash
# Run the full unit test suite (covering geometry, CSG, DXV3 Alpha,
# seamless loops, BPM & cloner beat pulse, Img→3D holes, cameras, and X-Ray)
DEVELOPER_DIR=/Library/Developer/CommandLineTools make test
```

```text
jackjester/
├── Cargo.toml              # Zero external dependencies (pure Rust std)
├── Makefile                # build, release, test, app (JackJester.app), install
├── macos/                  # Native Cocoa + WebKit macOS desktop wrapper
├── examples/               # Sample .bobby scenes & .step CAD part
├── cad/                    # Jacker_v1.1.FCStd reference CAD assembly
├── imports/                # Sample 2D artworks for Img→3D extrusion
├── presets/                # Saved scene, animation, and Img→3D presets
└── src/
    ├── main.rs             # CLI entrypoint & scene script spec
    ├── studio_ui.html      # Full WebGL2 + Web Audio studio interface
    ├── script.rs / scene.rs / mesh.rs / csg.rs / bvh.rs
    ├── render.rs           # PathTrace, Shader, Wireframe, X-Ray & denoising
    ├── beat_pulse.rs       # 31 Resolume curves, ADSR, BPM & cloner targeting
    ├── fx.rs / delay.rs / trifx.rs / gears.rs / rot_engine.rs
    ├── img2d.rs / geo_architect.rs / parametric_geo.rs / liquid.rs / hallucinate.rs
    ├── material_dyn.rs / lighting.rs / cad.rs / check.rs / export.rs
    ├── dxv.rs / video.rs / jobs.rs / server.rs / mcp.rs
    └── image.rs / json.rs / math.rs / presets.rs / ai.rs
```

---

## Troubleshooting

- **Git / Cargo prompts for Xcode license:** Prefix commands with `DEVELOPER_DIR=/Library/Developer/CommandLineTools`, or run `sudo xcodebuild -license accept` once.
- **Live microphone beat detection is blocked in browser:** Browsers require user gesture / mic permission; if blocked, use **`♪ Audio`** (load any local `.mp3`/`.wav`/`.m4a`), **`Manual / Tap`** with **BPM**, or **`Sequence (Seamless)`**.
- **Video export needs `ffmpeg`:** `DXV 3 with Alpha`, `PNG/EXR sequences`, and `GIF` work built-in. Install `ffmpeg` (`brew install ffmpeg`) for `MOV ProRes`, `MP4 H.264/HEVC`, and `WebM VP9/AV1`.
