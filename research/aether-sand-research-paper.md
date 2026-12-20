# Aether-Sand: Research Paper & Technical Blueprint

**Modernized Sci-Fi Falling-Sand Engine & AI-Assisted POC**

---

## 1. Executive Summary

This research paper outlines the architecture, game design, hardware budgets, and AI-assisted asset/code pipeline for building a *Noita*-style cellular automata proof of concept (POC) in a hard sci-fi setting. The primary objective is validating whether modern AI coding and asset tools can reliably implement a playable, cross-platform simulation running on:

* **Android Mobile:** Samsung Galaxy S9 (primary mobile target) and Samsung Galaxy S7 (optional floor)
* **Handheld PC:** Steam Deck
* **Desktop:** Windows & Linux (RTX 3070 GPU)

To hit 60 FPS across this hardware span while maximizing AI code-generation reliability (\~75%–85% of the codebase), the recommended architecture uses a **headless flat-array simulation core**, **32×32 dirty-rectangle chunking**, **single-texture GPU uploads**, and a **half-resolution emissive lighting shader**.

---

## 2. Tech Stack & Engine Architecture

### 2.1 Engine Comparison

| Stack | Mobile Perf | AI Code Ease | Cross-Platform | Notes |
| :--- | :---: | :---: | :---: | :--- |
| **Rust + Macroquad / WGPU** *(Recommended)* | 94/100 | 86/100 | 85/100 | Safe multithreading (Rayon), fast compile loops, clean Android APK packaging (`cargo-quad-apk`). |
| **C++20 + SDL3 / Raylib** *(Runner-Up)* | 98/100 | 90/100 | 72/100 | Closest to *Noita*'s Falling Everything Engine; Android NDK/CMake requires more manual setup. |
| **Godot 4 + C++ GDExtension** | 80/100 | 74/100 | 92/100 | Best built-in UI/controller tooling; offload the hot cellular loop to C++. |
| **Unity DOTS** | 82/100 | 62/100 | 88/100 | Solid burst performance, but heavier boilerplate and lower AI reliability. |

### 2.2 Core Architectural Pillars

1. **Single-Texture GPU Upload:** Step cellular pixels on the CPU inside flat arrays, then stream one RGBA texture per frame to OpenGL ES 3.0 / Vulkan.
2. **Dirty Rectangles & Sleep Flags:** Partition the world into **32×32** chunks and only update active chunks (falling pixels, thermal gradients, reactions). Static hull plating costs near-zero CPU.
3. **Decoupled Half-Res Lighting:** Render plasma, sparks, and arc conduits into a half-resolution (e.g., 256×144) emissive buffer for a modernized look without taxing mobile CPUs.
4. **Headless Simulation Core:** Keep the grid engine completely independent of windowing/OS libraries so AI agents can automatically write unit tests and benchmarks.

### 2.3 Compact Cell Data Layout (8 Bytes / Pixel)

A 512×288 world (\~147,456 cells) occupies only **\~1.18 MB**, fitting comfortably in mobile L2/L3 cache:

```rust
struct Cell {
    id: u8,         // Material ID (0..255)
    temp: i16,      // Kelvin delta (-200..4000)
    life: u8,       // Decay timer for plasma/steam
    flags: u8,      // Updated bit, powered, burning
    color_var: u8,  // Procedural grain noise seed
    vel_xy: [i8; 2] // Ballistic/jet motion
}
```

---

## 3. Target Hardware Budgets (60 FPS)

| Platform | CPU / GPU Profile | Recommended Sim Grid | Threads | Est. Active 32×32 Chunks | Key Mitigation |
| :--- | :--- | :---: | :---: | :---: | :--- |
| **Samsung S7** *(Optional)* | 4–8c / Adreno 530 | 384 × 216 | 2–3 | \~42 | Disable multi-pass bloom; allow 30 Hz step fallback. |
| **Samsung S9** *(Primary)* | 8c / Adreno 630 | 512 × 288 | 4 | \~95 | Use tight dirty-rect sub-image uploads / PBOs. |
| **Steam Deck** | Zen 2 4c/8t / RDNA 2 | 640 × 360 | 4–6 | \~190 | Keep CPU under \~4W via aggressive chunk sleeping. |
| **Windows / Linux (RTX 3070)** | Desktop / RTX 3070 | 1024 × 576+ | 8+ | \~520+ | Headroom for GPU compute experiments & HDR bloom. |

---

## 4. Sci-Fi Game Design & Material Matrix

| Material | Phase | Density | Thermal | Behavior & Emergent Reactions |
| :--- | :--- | :---: | :--- | :--- |
| **Hull Alloy** | Solid (Static) | 7.8 g/cm³ | Melts @ 1600 K | Bulkheads & corridors. Slowly corroded by Nano-Acid. |
| **Regolith Dust** | Powder | 1.6 g/cm³ | Stable | Piles into slopes; settles through liquids; absorbs plasma heat. |
| **Cryo-Coolant** | Liquid | 1.1 g/cm³ | 180 K | Flows through grates. Quenches Plasma into Cryo-Steam; dilutes Nano-Acid. |
| **Plasma** | Gas / Fire | 0.02 g/cm³ | 3200 K | Rises & flickers. Vaporizes Coolant; lights nearby cells via emissive buffer. |
| **Nano-Acid** | Liquid (Corrosive) | 1.3 g/cm³ | 305 K | Self-replicating gel that dissolves Hull Alloy & Regolith. |
| **Cryo-Steam** | Gas | 0.01 g/cm³ | 390 K | Rising vapor produced by Plasma + Coolant; dissipates over time. |

**Core POC Gameplay Loop:**

1. **Breach & Traverse:** Navigate a derelict cargo deck with a low-gravity jetpack and grapple.
2. **Modular 3-Slot Emitter:** *Trigger → Carrier Payload → Catalyst Mod* (e.g., *Acid Spray + Igniter*).
3. **Environmental Chain Reactions:** Rupture coolant pipes to quench fires or dissolve bulkheads to drop onto turrets.
4. **Win Condition:** Reach the lower airlock with hull/oxygen integrity above zero.

---

## 5. AI Asset Generation Pipeline

Falling-sand games invert the traditional indie art bottleneck: the playable world requires **zero hand-drawn tilesets** because terrain is shaded procedurally using noise hashes and palette ramps. That lets you route work efficiently across your exact AI toolset:

### 5.1 Recommended POC Effort Allocation

* **Procedural Palettes & Noise Scripts:** \~55%
* **Meshy 3D-to-Pixel Props (with Normal Maps):** \~18%
* **Parallax Backgrounds & UI Icons:** \~15%
* **Shaders & Procedural Audio Scripts:** \~12%

### 5.2 Tool Routing Matrix

| Tool | Primary Role | Best Output for This POC |
| :--- | :--- | :--- |
| **Claude 5.5** | Primary Pipeline Architect | Headless Blender/Python `.glb` → pixel sprite + normal map baker, atlas packer, and normal-lit emissive shaders. |
| **GLM 5.3** | Batch Data & Procedural Audio | Bulk material TOML/JSON tables (densities, temps, reactions), color ramp LUTs, and Python/Rust SFX synth scripts. |
| **Meshy** | 3D Props, Player Rig & Turrets | Low-poly hard-surface 3D models (suit, drone, turret, crate, emitter) baked orthographically down to 24×24–48×48 sprites. |
| **Gemini Neon** | Parallax Backgrounds & Style Guides | Low-contrast derelict station background layers (far bulkheads, reactor silhouettes, distant nebula) & palette sheets. |
| **Astra 6.3** | UI Icons & Emitter Glyphs | Crisp 24×24 HUD icons for emitter slots, oxygen/hull gauges, and mobile touch controls. |

### 5.3 The 3-Step POC Asset Shortcut

1. **Start with zero external images for terrain:** Color every cell procedurally using a 4–6 shade palette ramp plus a position-based hash.
2. **Bake only 3–5 Meshy props:** Generate the player suit, drone, turret, crate, and emitter tool, then render them orthographically to pixel albedo PNGs **plus tangent-space normal maps** so plasma flashes dynamically light them.
3. **Skip frame-by-frame AI sprite sheets:** Rotate baked sprites with procedural thruster flames and recoil offsets—sharper silhouettes and far easier for AI to integrate cleanly.

### 5.4 Starter Prompts

* **Claude 5.5:** *"Write a headless Blender Python script that loads a .glb model, sets an orthographic camera, and renders a 32x32 albedo PNG plus a matching tangent-space normal map with crisp nearest-neighbor filtering."*
* **GLM 5.3:** *"Generate a TOML file defining 12 hard sci-fi cellular automata materials (alloy, regolith, coolant, plasma, nano-acid, steam, etc.) with 4-hex color ramps, density, thermal limits, and pairwise reaction rules."*
* **Meshy:** *"Low-poly hard-surface industrial sci-fi security drone, chunky silhouette, matte slate armor with subtle amber visor strip, symmetrical orthographic profile, clean topology, no tiny floating cables."*
* **Gemini Neon:** *"Side-scrolling 2D game background layer, distant derelict orbital station interior, muted dark slate and teal atmosphere, low contrast so foreground bright plasma and sprites pop, seamless horizontal edges."*
* **Astra 6.3:** *"Minimalist flat sci-fi HUD icon set on transparent dark background: plasma nozzle, coolant canister, nano-acid droplet, thruster pack, crisp silhouette readable at 24x24 pixels, teal and amber accents."*

---

## 6. AI-Assisted Implementation Roadmap

* **Phase 1 (Days 1–3) — Headless Grid Core:** Flat-array `World` struct with solid, powder, liquid, and gas rules plus automated mass-conservation unit tests.
* **Phase 2 (Days 4–7) — Renderer & Chunking:** 32×32 dirty-rect tracking, 4-color checkerboard multithreading, single-texture GPU upload, and half-res emissive glow.
* **Phase 3 (Week 2) — Playable Player, Assets & Emitter:** Pixel-stepping AABB collision, jetpack physics, Meshy-baked sprites with normal maps, and a 3-slot emitter tool.
* **Phase 4 (Week 3) — Cross-Platform Export:** Profile on Linux (RTX 3070) → Steam Deck → Android S9 APK, adding touch controls and dynamic resolution fallback for S7.