"""Runs src/vfx/stains.wesl by itself, without building the game: marks of every kind from fresh to dry.

python3 tools/playtest/stains.py OUT.png

Columns are ages: 0.03, 0.4, 1.2, 3, 8 and 30 seconds. Rows: drops, splashes, smears, scraps, pools of
blood, of black water and of bats, dying grass, grooves. Prints what the shader compiler has to say.
"""

import base64
import random
import re
import sys

import numpy as np
from PIL import Image
from playwright.sync_api import sync_playwright

from game import BROWSER, FLAGS, REPO, WORK, serve

s = (REPO / "src/vfx/stains.wesl").read_text()
s = re.sub(r"import bevy_sprite_render::\{.*?\};", "", s, flags=re.S).replace(
    "@if(SRGB_OUTPUT)\nimport bevy_render::color_operations::linear_to_srgb;", ""
)
s = s.replace("constants::MATERIAL_BIND_GROUP", "0").replace(
    "@if(SRGB_OUTPUT)\n    return vec4(linear_to_srgb(color.rgb), 1.0);\n@else\n", ""
)
s = (
    """struct G{time:f32}
@group(0) @binding(1) var<uniform> globals:G;
struct VertexOutput{@builtin(position) position:vec4<f32>,@location(2) uv:vec2<f32>,@location(3) world_tangent:vec4<f32>,@location(4) color:vec4<f32>}
@vertex fn vs(@location(0) p:vec2<f32>,@location(1) uv:vec2<f32>,@location(2) c:vec4<f32>,@location(3) t:vec4<f32>)->VertexOutput{return VertexOutput(vec4(p,0.,1.),uv,t,c);}
"""
    + s
)
colors = (REPO / "src/vfx/stains.rs").read_text().split("const TONES", 1)[1].split("];", 1)[0]
colors = [
    int(tone.replace("_", ""), 16) for tone in re.findall(r"0x([0-9A-F]{2}_[0-9A-F]{4})", colors)
]
tones = [
    ((tone >> shift) & 255) / 255 if shift >= 0 else 1.0
    for tone in colors
    for shift in (16, 8, 0, -1)
]
W, H = 960, 560
V = []


def quad(cx, cy, born, seed, fil, kind, a, b, turn):
    e = max(a, b) * 1.5 + 3
    if kind in (1, 4):
        ex, ey = a * 1.5 + 2, b * 1.5 + 2
    else:
        ex = ey = e
    ex, ey = int(ex) + 1, int(ey) + 1
    P = [(-ex, -ey), (ex, -ey), (ex, ey), (-ex, -ey), (ex, ey), (-ex, ey)]
    for x, y in P:
        V.extend(
            [(cx + x) / W * 2 - 1, 1 - (cy - y) / H * 2, x, y, born, seed, fil, kind, a, b, turn, 0]
        )


random.seed(5)
NOW = 100.0
ages = [0.03, 0.4, 1.2, 3, 8, 30]
for k, age in enumerate(ages):
    x0 = k * 160
    for j in range(8):
        quad(
            x0 + 14 + j * 18,
            18,
            NOW - age,
            random.random(),
            0,
            0,
            1.0 + j * 0.25,
            1.0 + j * 0.12,
            random.random() * 6,
        )
    for j in range(5):
        quad(
            x0 + 18 + j * 30,
            50,
            NOW - age,
            random.random(),
            0,
            0,
            3 + j * 0.7,
            2 + j * 0.45,
            random.random() * 0.6 - 0.3,
        )
    for j in range(5):
        quad(
            x0 + 18 + j * 30,
            85,
            NOW - age,
            random.random(),
            j % 2 and 0,
            0,
            6 + j * 1.2,
            1.3 + j * 0.15,
            j * 0.7,
        )
    for j in range(5):
        quad(
            x0 + 18 + j * 30,
            118,
            NOW - age,
            random.random(),
            0,
            2 + j % 2,
            3.4,
            2.4,
            random.random() * 6,
        )
    for j in range(3):
        quad(x0 + 78, 170 + j * 50, NOW - age, random.random(), 0, 1, 28, 13.5, 0)
    quad(x0 + 78, 320, NOW - age, random.random(), 1, 1, 28, 13.5, 0)
    quad(x0 + 78, 370, NOW - age, random.random(), 2, 1, 14, 7, 0)
    quad(x0 + 78, 440, NOW - age, random.random(), 4, 4, 45, 23, 0)
    for j in range(5):
        quad(x0 + 18 + j * 30, 510, NOW - age, random.random(), 3, 5, 5 + j * 1.5, 0.5 + j * 0.3, j * 0.7)
js = """async([src,V,tones,W,H,now])=>{const cv=document.createElement('canvas');cv.width=W;cv.height=H;document.body.append(cv);const ad=await navigator.gpu.requestAdapter();const d=await ad.requestDevice();const errs=[];d.addEventListener('uncapturederror',e=>errs.push(e.error.message));
const m=d.createShaderModule({code:src});const info=await m.getCompilationInfo();for(const x of info.messages)errs.push(x.type+' '+x.lineNum+' '+x.message);if(errs.length)return [errs,'',0];
const tex=d.createTexture({size:[W,H],format:'rgba8unorm',usage:17});const vb=d.createBuffer({size:V.length*4,usage:40});d.queue.writeBuffer(vb,0,new Float32Array(V));const ub=d.createBuffer({size:tones.length*4,usage:72});d.queue.writeBuffer(ub,0,new Float32Array(tones));const g=d.createBuffer({size:16,usage:72});d.queue.writeBuffer(g,0,new Float32Array([now,0,0,0]));
const pl=await d.createRenderPipelineAsync({layout:'auto',vertex:{module:m,entryPoint:'vs',buffers:[{arrayStride:48,attributes:[{shaderLocation:0,offset:0,format:'float32x2'},{shaderLocation:1,offset:8,format:'float32x2'},{shaderLocation:2,offset:16,format:'float32x4'},{shaderLocation:3,offset:32,format:'float32x4'}]}]},fragment:{module:m,entryPoint:'fragment',targets:[{format:'rgba8unorm'}]}});
const bg=d.createBindGroup({layout:pl.getBindGroupLayout(0),entries:[{binding:0,resource:{buffer:ub}},{binding:1,resource:{buffer:g}}]});const bpr=Math.ceil(W*4/256)*256;const rb=d.createBuffer({size:bpr*H,usage:9});const e=d.createCommandEncoder();const p=e.beginRenderPass({colorAttachments:[{view:tex.createView(),loadOp:'clear',storeOp:'store',clearValue:[.26,.33,.235,1]}]});p.setPipeline(pl);p.setBindGroup(0,bg);p.setVertexBuffer(0,vb);p.draw(V.length/12);p.end();e.copyTextureToBuffer({texture:tex},{buffer:rb,bytesPerRow:bpr},[W,H]);d.queue.submit([e.finish()]);await rb.mapAsync(1);const a=new Uint8Array(rb.getMappedRange());let s='';for(let i=0;i<a.length;i+=8192)s+=String.fromCharCode(...a.subarray(i,i+8192));return [errs,btoa(s),bpr]}"""
(WORK / "blank").mkdir(parents=True, exist_ok=True)
(WORK / "blank/index.html").write_text("<html><body></body></html>")
with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=str(BROWSER), args=FLAGS)
    page = browser.new_page()
    page.goto(serve(WORK / "blank"))
    errors, raw, stride = page.evaluate(js, [s, V, tones, W, H, NOW])
    browser.close()
if errors:
    raise SystemExit("\n".join(errors[:6]))
print("the shader compiles")
picture = np.frombuffer(base64.b64decode(raw), np.uint8).reshape(H, stride // 4, 4)[:, :W, :3]
Image.fromarray(picture).resize((W * 2, H * 2), 0).save(sys.argv[1])
