"""Runs src/vfx/flesh.wesl on real frames, without building the game: what soaks into a body, and what
pulls at it.

python3 tools/playtest/flesh.py OUT.mp4 [--sheet enemies/risen_34.png] [--row 0] [--column 0]

In the first row blood soaks into him, 0 to 60 pixels high. In the second the dark does what it can: his
chest opens, his arms blacken, his wounds tear open, all of that, and he goes out. Prints what the shader compiler has to say. `render` draws any other list of
frames, and `stage.py` puts whole scenes together from it.

It samples the sheet the way the game does, on purpose: a shader that does so inside a branch is refused
by the browser, and the game then quits as soon as a map loads. CI doesn't see that.
"""

import argparse
import base64
import re
import subprocess

import numpy as np
from PIL import Image
from playwright.sync_api import sync_playwright

from game import BROWSER, FLAGS, REPO, WORK, serve

CELL = 96
GROUND = (0.055, 0.09, 0.047)  # moss, linear
HEAD = """struct G{time:f32}
struct Sprite{vertex_scale:vec2<f32>}
@group(0) @binding(1) var<uniform> globals:G;
@group(0) @binding(2) var<uniform> sprite:Sprite;
@group(0) @binding(3) var<uniform> cut:vec4<f32>;
@group(0) @binding(4) var sheet:texture_2d<f32>;
@group(0) @binding(5) var nearest:sampler;
struct VertexOutput{@builtin(position) position:vec4<f32>,@location(0) uv:vec2<f32>,@location(1) @interpolate(flat) instance_index:u32}
@vertex fn vs(@builtin(vertex_index) i:u32)->VertexOutput{let p=vec2(f32((i<<1u)&2u),f32(i&2u));return VertexOutput(vec4(p.x*2.-1.,1.-p.y*2.,0.,1.),p,0u);}
fn sample_sprite_texture(uv:vec2<f32>,i:u32)->vec4<f32>{return textureSample(sheet,nearest,(cut.xy+clamp(uv*96.,vec2(.5),vec2(95.5)))/vec2<f32>(textureDimensions(sheet)));}
fn get_final_color(c:vec4<f32>,i:u32)->vec4<f32>{return vec4(select(GROUND,c.rgb,c.a>.5),1.);}
"""
DRAW = """async([src,sheets,draws,W,H,cols])=>{const ad=await navigator.gpu.requestAdapter();const d=await ad.requestDevice();const errs=[];d.addEventListener('uncapturederror',e=>errs.push(e.error.message));
const m=d.createShaderModule({code:src});const info=await m.getCompilationInfo();for(const x of info.messages)errs.push(x.type+' '+x.lineNum+' '+x.message);if(errs.length)return [errs,[],0];
const tex=[];for(const [w,h,b] of sheets){const a=Uint8Array.from(atob(b),c=>c.charCodeAt(0));const t=d.createTexture({size:[w,h],format:'rgba8unorm-srgb',usage:6});d.queue.writeTexture({texture:t},a,{bytesPerRow:w*4},[w,h]);tex.push(t.createView())}
const out=d.createTexture({size:[W,H],format:'rgba8unorm-srgb',usage:17});
const pl=await d.createRenderPipelineAsync({layout:'auto',vertex:{module:m,entryPoint:'vs'},fragment:{module:m,entryPoint:'fragment',targets:[{format:'rgba8unorm-srgb'}]}});
const buf=(a,n)=>{const b=d.createBuffer({size:n||a.length*4,usage:72});d.queue.writeBuffer(b,0,new Float32Array(a));return b};
const sp=buf([96,96,0,0]);const near=d.createSampler();const bpr=Math.ceil(W*4/256)*256;const res=[];
for(const frame of draws){const rb=d.createBuffer({size:bpr*H,usage:9});const e=d.createCommandEncoder();const p=e.beginRenderPass({colorAttachments:[{view:out.createView(),loadOp:'clear',storeOp:'store',clearValue:[1,0,1,1]}]});p.setPipeline(pl);
frame.forEach(([s,x,y,time,look],k)=>{const bg=d.createBindGroup({layout:pl.getBindGroupLayout(0),entries:[{binding:20,resource:{buffer:buf(look)}},{binding:1,resource:{buffer:buf([time,0,0,0])}},{binding:2,resource:{buffer:sp}},{binding:3,resource:{buffer:buf([x,y,0,0])}},{binding:4,resource:tex[s]},{binding:5,resource:near}]});
p.setViewport((k%cols)*96,Math.floor(k/cols)*96,96,96,0,1);p.setBindGroup(0,bg);p.draw(3)});
p.end();e.copyTextureToBuffer({texture:out},{buffer:rb,bytesPerRow:bpr},[W,H]);d.queue.submit([e.finish()]);await rb.mapAsync(1);const a=new Uint8Array(rb.getMappedRange());let s='';for(let i=0;i<a.length;i+=8192)s+=String.fromCharCode(...a.subarray(i,i+8192));res.push(btoa(s));rb.destroy()}
return [errs,res,bpr]}"""


def linear(number):
    """A color as the shader wants it, from 0xRRGGBB."""
    parts = [(number >> shift & 255) / 255 for shift in (16, 8, 0)]
    return [p / 12.92 if p <= 0.04045 else ((p + 0.055) / 1.055) ** 2.4 for p in parts] + [1.0]


BLOOD = (0x320006, 0x6C000D, 0xA60011, 0xD61E22)


def look(clock=0.0, seed=7.0, bend=(0, 0, 0, 0), wounds=(0, 0, 0, 0), filling=BLOOD, pull=(0, 0, 0, 0),
         soak=0.0, runs_up=True, tones=BLOOD, dark_side=(0, 0, 0, 0), cuts=()):
    """The uniform of flesh.rs, in its order."""
    values = [*bend, *wounds]
    for tone in filling[:3]:
        values += linear(tone)
    for cut in range(7):
        values += [*cuts[cut], 0] if cut < len(cuts) else [0] * 4
    values += [*pull, soak, float(runs_up), seed, clock]
    for tone in tones:
        values += linear(tone)
    return [float(v) for v in [*values, *dark_side]]


def cuts_on(who, row, column, seed=7):
    """Where the wounds of `who` are in a cell of his sheet, as flesh.rs picks them."""
    table = np.fromfile(REPO / f"src/vfx/wounds/{who}.bin", np.uint8).reshape(-1, 10, 10, 3)
    return [table[row, column, (seed + cut * 3) % 10].tolist() for cut in range(7)]


def render(sheets, draws, columns, key=None):
    """Pictures of `draws`: for each, a list of (sheet number, cell x, cell y, seconds, look). Where there
    is no body they show the ground, or the 8-bit color `key`."""
    source = (REPO / "src/vfx/flesh.wesl").read_text()
    source = re.sub(r"import bevy_sprite_render::\{.*?\n\};", "", source, flags=re.S)
    source = source.replace("constants::MATERIAL_BIND_GROUP", "0")
    ground = GROUND if key is None else tuple(float(one > 127) for one in key)
    source = HEAD.replace("GROUND", f"vec3{ground}") + source
    packed = []
    for name in sheets:
        image = Image.open(REPO / "assets" / name).convert("RGBA")
        packed.append([*image.size, base64.b64encode(image.tobytes()).decode()])
    width, height = columns * CELL, -(-len(draws[0]) // columns) * CELL
    (WORK / "blank").mkdir(parents=True, exist_ok=True)
    (WORK / "blank/index.html").write_text("<html><body></body></html>")
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=str(BROWSER), args=FLAGS)
        page = browser.new_page()
        page.goto(serve(WORK / "blank"))
        out = []
        for first in range(0, len(draws), 60):
            errors, raw, stride = page.evaluate(
                DRAW, [source, packed, draws[first : first + 60], width, height, columns]
            )
            if errors:
                raise SystemExit("\n".join(errors[:6]))
            for one in raw:
                rows = np.frombuffer(base64.b64decode(one), np.uint8).reshape(height, stride // 4, 4)
                out.append(rows[:, :width, :3])
        browser.close()
    return out


def film(pictures, out, zoom=3, fps=30):
    height, width = pictures[0].shape[:2]
    pipe = subprocess.Popen(
        f"ffmpeg -loglevel error -y -f rawvideo -pix_fmt rgb24 -s {width}x{height} -r {fps} -i - "
        f"-vf scale={width * zoom}:{height * zoom}:flags=neighbor -c:v libx264 -crf 18 "
        "-pix_fmt yuv420p -movflags +faststart".split() + [out],
        stdin=subprocess.PIPE,
    )
    for one in pictures:
        pipe.stdin.write(one.tobytes())
    pipe.stdin.close()
    pipe.wait()


def main():
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("out")
    parser.add_argument("--sheet", default="enemies/risen_34.png")
    parser.add_argument("--row", type=int, default=0)
    parser.add_argument("--column", type=int, default=0)
    args = parser.parse_args()
    at = args.column * CELL, args.row * CELL
    cuts = cuts_on("risen", args.row, args.column) if "risen" in args.sheet else ()
    draws = []
    for t in range(120):
        now, share = t / 30, min(t / 60, 1)
        worst = (share, 7, 0, 0)
        rows = [look(now, soak=soak) for soak in (0, 8, 16, 32, 60)] + [
            look(now, soak=12, dark_side=(12 * share, 0, 0, 0)),
            look(now, soak=12, dark_side=(0, 12 * share, 0, 0)),
            look(now, soak=12, wounds=worst, dark_side=(0, 0, 1, 0), cuts=cuts),
            look(now, soak=12, wounds=worst, dark_side=(12, 3 + 9 * share, 1, 0), cuts=cuts),
            look(now, soak=12, dark_side=(12, 3, 1, 2 * share)),
        ]
        draws.append([(0, *at, now, one) for one in rows])
    film(render([args.sheet], draws, 5), args.out)
    print("the shader compiles")


if __name__ == "__main__":
    main()
