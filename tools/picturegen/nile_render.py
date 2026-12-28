"""Offline orthographic sprite renderer. No OpenGL dependency in the game."""

from math import cos, pi, sin

import moderngl as gl
import numpy as np
from PIL import Image

PX = 96
AA = 3
SUN = (0.15, 0.94, 1.14)
LIGHTS = [SUN] + [
    (cos(i * pi / 4), sin(i * pi / 4), 0.48 + 0.75 * (i % 2)) for i in range(8)
]
SHADOW = 1024


class Renderer:
    def __init__(self):
        ctx = self.ctx = gl.create_standalone_context(backend="egl")
        ctx.enable(gl.DEPTH_TEST)
        self.shadow = ctx.program(
            vertex_shader="""#version 330
            in vec3 pos;
            uniform mat3 basis;
            void main() { gl_Position=vec4(basis*pos,1); }
        """,
            fragment_shader="""#version 330
            void main() {}
        """,
        )
        self.maps = []
        for i in range(len(LIGHTS)):
            depth = ctx.depth_texture((SHADOW, SHADOW))
            depth.repeat_x = depth.repeat_y = False
            self.maps.append(ctx.framebuffer(depth_attachment=depth))
        # Unroll sampler array indexing for OpenGL 3.3.
        samples = "".join(
            f"light[{i}]=visibility(shadows[{i}],basis[{i}]);\n"
            for i in range(len(LIGHTS))
        )
        self.paint = ctx.program(
            vertex_shader="""#version 330
            in vec3 pos, color, normal;
            out vec3 rgb, n, p;
            uniform vec2 size;
            uniform float tiles;
            void main() {
                p=pos; rgb=color; n=normal;
                vec2 pixel=vec2(48.*(p.x-p.y),24.*(tiles-p.x-p.y)+58.788*p.z);
                gl_Position=vec4(2.*pixel/size-vec2(0,1),-dot(p,vec3(.15,.15,.12)),1.);
            }
        """,
            fragment_shader="""#version 330
            in vec3 rgb,n,p;
            uniform sampler2DShadow shadows[9];
            uniform mat3 basis[9];
            out vec4 result;
            float visibility(sampler2DShadow map, mat3 m) {
                vec3 uv=m*(p+.009*n)*.5+.5;
                return texture(map, uv-vec3(0,0,.0006));
            }
            float noise(vec3 v) {
                v=fract(v*.1031);
                v+=dot(v,v.yzx+33.33);
                return fract((v.x+v.y)*v.z)-.5;
            }
            void main(){
                float light[9];
            """
            + samples
            + """
                float bounce=0.;
                for (int i=1;i<9;i++) bounce+=light[i];
                float sun=max(0.,dot(n,normalize(vec3(.15,.94,1.14))))*light[0];
                vec3 shade=vec3(.45,.47,.56)+vec3(.27,.25,.21)*bounce/8.
                    +vec3(.56,.51,.4)*sun;
                float grain=noise(floor(p*54.))*.115+noise(floor(p*17.))*.052;
                result=vec4(rgb*shade*(1.+grain),1.);
            }
        """,
        )
        self.paint["shadows"].value = tuple(range(9))
        bases = []
        for direction in LIGHTS:
            z = np.array(direction) / np.linalg.norm(direction)
            x = np.cross(z, [0, 0, 1])
            x /= np.linalg.norm(x)
            bases.append(np.array([x / 4, np.cross(z, x) / 4, -z / 5], "f").T.copy())
        self.bases = bases
        self.paint["basis"].write(np.array(bases).tobytes())

    def draw(self, triangles, tiles, headroom=124):
        ctx = self.ctx
        vertices = np.array([t for t, _ in triangles], "f")
        vertices[:, :, :2] -= tiles / 2
        normals = np.cross(
            vertices[:, 1] - vertices[:, 0], vertices[:, 2] - vertices[:, 0]
        )
        normals /= np.maximum(1e-8, np.linalg.norm(normals, axis=1)[:, None])
        colors = np.array([bytes.fromhex(c) for _, c in triangles], dtype="S3")
        colors = colors.view(np.uint8).reshape(-1, 3) / 255.0
        attrs = np.repeat(np.hstack((colors, normals)), 3, axis=0)
        w = tiles * PX
        h = w // 2 + headroom
        target = ctx.simple_framebuffer((w * AA, h * AA), components=4)
        self.paint["size"].value = w, h
        self.paint["tiles"].value = tiles
        for side in range(4):
            data = np.column_stack((vertices.reshape(-1, 3), attrs)).astype("f")
            buf = ctx.buffer(data.tobytes())
            shadow = ctx.vertex_array(self.shadow, [(buf, "3f 24x", "pos")])
            main = ctx.vertex_array(
                self.paint, [(buf, "3f 3f 3f", "pos", "color", "normal")]
            )
            for i, fb in enumerate(self.maps):
                fb.use()
                fb.clear()
                self.shadow["basis"].write(self.bases[i].tobytes())
                shadow.render()
                fb.depth_attachment.use(i)
            target.use()
            target.clear()
            main.render()
            image = Image.frombytes("RGBA", target.size, target.read(components=4))
            image = image.transpose(Image.Transpose.FLIP_TOP_BOTTOM)
            assert image.getbbox()[1] > 0, "raise the headroom"
            yield image.resize((w, h), Image.Resampling.LANCZOS)
            shadow.release()
            main.release()
            buf.release()
            vertices[:, :, :2] = np.stack(
                (-vertices[:, :, 1], vertices[:, :, 0]), axis=-1
            )
            attrs[:, 3:5] = np.stack((-attrs[:, 4], attrs[:, 3]), axis=-1)
        target.release()
