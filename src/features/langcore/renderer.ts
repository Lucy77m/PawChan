// pattern: Imperative Shell
//! WebGL2 drawing of layered textured meshes with stencil clipping.
import { eyeFrames, isPartShown, meshPositions, type DeformContext, type Pose } from "./deform";
import type { LangcorePart, LangcoreRig } from "./rig";

export type ViewBox = { x: number; y: number; w: number; h: number };

const VERTEX = `#version 300 es
in vec2 a_position;
in vec2 a_uv;
uniform vec4 u_view;
out vec2 v_uv;
void main() {
    v_uv = a_uv;
    gl_Position = vec4(a_position * u_view.xy + u_view.zw, 0.0, 1.0);
}`;

const FRAGMENT = `#version 300 es
precision mediump float;
in vec2 v_uv;
uniform sampler2D u_texture;
uniform float u_opacity;
uniform bool u_mask;
out vec4 color;
void main() {
    color = texture(u_texture, v_uv) * u_opacity;
    if (u_mask && color.a < 0.5) discard;
}`;

type Mesh = {
    part: LangcorePart;
    vao: WebGLVertexArrayObject;
    positions: WebGLBuffer;
    buffers: WebGLBuffer[];
    texture: WebGLTexture;
    vertices: Float32Array;
    count: number;
};

/** Parts are either cropped to their bounds or painted on the full canvas. */
export function textureCoordinates(part: LangcorePart, rig: LangcoreRig, image: { width: number; height: number }): Float32Array {
    const full = image.width === rig.width && image.height === rig.height
        && (part.w < rig.width || part.h < rig.height);
    const uv = new Float32Array((part.cols + 1) * (part.rows + 1) * 2);
    let index = 0;
    for (let row = 0; row <= part.rows; row++) {
        for (let col = 0; col <= part.cols; col++) {
            const u = col / part.cols;
            const v = row / part.rows;
            uv[index++] = full ? (part.x + part.w * u) / rig.width : u;
            uv[index++] = full ? (part.y + part.h * v) / rig.height : v;
        }
    }
    return uv;
}

export function gridIndices(cols: number, rows: number): Uint16Array {
    const indices = new Uint16Array(cols * rows * 6);
    let index = 0;
    for (let row = 0; row < rows; row++) {
        for (let col = 0; col < cols; col++) {
            const a = row * (cols + 1) + col;
            const b = a + cols + 1;
            indices.set([a, a + 1, b, b, a + 1, b + 1], index);
            index += 6;
        }
    }
    return indices;
}

/** Fit `box` inside the canvas, centred and resting on the bottom edge. */
export function viewTransform(box: ViewBox, width: number, height: number, scale: number): [number, number, number, number] {
    const fit = Math.min(width / box.w, height / box.h) * scale;
    const sx = (2 * fit) / width;
    const sy = (2 * fit) / height;
    return [sx, -sy, -(box.x + box.w / 2) * sx, -1 + (box.y + box.h) * sy];
}

function shader(gl: WebGL2RenderingContext, type: number, source: string): WebGLShader {
    const result = gl.createShader(type)!;
    gl.shaderSource(result, source);
    gl.compileShader(result);
    if (!gl.getShaderParameter(result, gl.COMPILE_STATUS)) {
        throw new Error(`LangCore shader failed: ${gl.getShaderInfoLog(result) ?? ""}`);
    }
    return result;
}

export class LangcoreRenderer {
    private readonly gl: WebGL2RenderingContext;
    private readonly program: WebGLProgram;
    private readonly view: WebGLUniformLocation;
    private readonly opacity: WebGLUniformLocation;
    private readonly mask: WebGLUniformLocation;
    private readonly meshes: Mesh[] = [];
    private readonly byId = new Map<string, Mesh>();
    private readonly eyes;
    private readonly hasClosedEyes: boolean;
    private readonly hasClosedMouth: boolean;
    private readonly hasPout: boolean;

    constructor(
        readonly canvas: HTMLCanvasElement,
        private readonly rig: LangcoreRig,
        images: ReadonlyMap<string, TexImageSource & { width: number; height: number }>,
    ) {
        const gl = canvas.getContext("webgl2", { alpha: true, premultipliedAlpha: true, stencil: true, antialias: true });
        if (!gl) throw new Error("WebGL2 is unavailable");
        this.gl = gl;
        const program = gl.createProgram()!;
        gl.attachShader(program, shader(gl, gl.VERTEX_SHADER, VERTEX));
        gl.attachShader(program, shader(gl, gl.FRAGMENT_SHADER, FRAGMENT));
        gl.bindAttribLocation(program, 0, "a_position");
        gl.bindAttribLocation(program, 1, "a_uv");
        gl.linkProgram(program);
        if (!gl.getProgramParameter(program, gl.LINK_STATUS)) throw new Error("LangCore program failed to link");
        this.program = program;
        this.view = gl.getUniformLocation(program, "u_view")!;
        this.opacity = gl.getUniformLocation(program, "u_opacity")!;
        this.mask = gl.getUniformLocation(program, "u_mask")!;

        gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, true);
        for (const part of rig.parts) {
            const image = images.get(part.file);
            if (!image) throw new Error(`Missing LangCore layer ${part.file}`);
            const vao = gl.createVertexArray()!;
            gl.bindVertexArray(vao);
            const vertices = new Float32Array((part.cols + 1) * (part.rows + 1) * 2);
            const positions = gl.createBuffer()!;
            gl.bindBuffer(gl.ARRAY_BUFFER, positions);
            gl.bufferData(gl.ARRAY_BUFFER, vertices.byteLength, gl.DYNAMIC_DRAW);
            gl.enableVertexAttribArray(0);
            gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
            const uvs = gl.createBuffer()!;
            gl.bindBuffer(gl.ARRAY_BUFFER, uvs);
            gl.bufferData(gl.ARRAY_BUFFER, textureCoordinates(part, rig, image), gl.STATIC_DRAW);
            gl.enableVertexAttribArray(1);
            gl.vertexAttribPointer(1, 2, gl.FLOAT, false, 0, 0);
            const indices = gridIndices(part.cols, part.rows);
            const elements = gl.createBuffer()!;
            gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, elements);
            gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, indices, gl.STATIC_DRAW);
            const texture = gl.createTexture()!;
            gl.bindTexture(gl.TEXTURE_2D, texture);
            gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
            gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
            gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
            gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, image);
            gl.generateMipmap(gl.TEXTURE_2D);
            const mesh = { part, vao, positions, buffers: [positions, uvs, elements], texture, vertices, count: indices.length };
            this.meshes.push(mesh);
            this.byId.set(part.id, mesh);
        }
        gl.bindVertexArray(null);
        this.eyes = eyeFrames(rig);
        this.hasClosedEyes = rig.parts.some((part) => part.kind === "eyeClosed");
        this.hasClosedMouth = rig.parts.some((part) => part.kind === "mouthClosed");
        this.hasPout = rig.parts.some((part) => part.kind === "mouthPout");
    }

    private context(mesh: Mesh, pose: Pose): DeformContext {
        return { rig: this.rig, pose, part: mesh.part, eye: this.eyes.get(mesh.part.side) ?? null };
    }

    render(pose: Pose, box: ViewBox, scale: number) {
        const gl = this.gl;
        gl.viewport(0, 0, this.canvas.width, this.canvas.height);
        gl.clearColor(0, 0, 0, 0);
        gl.clearStencil(0);
        gl.clear(gl.COLOR_BUFFER_BIT | gl.STENCIL_BUFFER_BIT);
        gl.useProgram(this.program);
        gl.uniform4fv(this.view, viewTransform(box, this.canvas.width, this.canvas.height, scale));
        gl.enable(gl.BLEND);
        gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);

        for (const mesh of this.meshes) {
            meshPositions(mesh.part, this.context(mesh, pose), mesh.vertices);
            gl.bindBuffer(gl.ARRAY_BUFFER, mesh.positions);
            gl.bufferSubData(gl.ARRAY_BUFFER, 0, mesh.vertices);
        }

        let reference = 0;
        for (const mesh of this.meshes) {
            const { part } = mesh;
            if (!isPartShown(part, pose, this.hasClosedEyes, this.hasClosedMouth, this.hasPout)) continue;
            const clip = part.clipBy ? this.byId.get(part.clipBy) : undefined;
            if (clip) {
                reference = (reference % 255) + 1;
                gl.enable(gl.STENCIL_TEST);
                gl.colorMask(false, false, false, false);
                gl.stencilFunc(gl.ALWAYS, reference, 0xff);
                gl.stencilOp(gl.KEEP, gl.KEEP, gl.REPLACE);
                this.draw(clip, true);
                gl.colorMask(true, true, true, true);
                gl.stencilFunc(gl.EQUAL, reference, 0xff);
                gl.stencilOp(gl.KEEP, gl.KEEP, gl.KEEP);
            }
            this.draw(mesh, false);
            if (clip) gl.disable(gl.STENCIL_TEST);
        }
        gl.bindVertexArray(null);
    }

    private draw(mesh: Mesh, mask: boolean) {
        const gl = this.gl;
        gl.uniform1f(this.opacity, mask ? 1 : mesh.part.opacity);
        gl.uniform1i(this.mask, mask ? 1 : 0);
        gl.bindTexture(gl.TEXTURE_2D, mesh.texture);
        gl.bindVertexArray(mesh.vao);
        gl.drawElements(gl.TRIANGLES, mesh.count, gl.UNSIGNED_SHORT, 0);
    }

    dispose() {
        const gl = this.gl;
        for (const mesh of this.meshes) {
            gl.deleteTexture(mesh.texture);
            gl.deleteVertexArray(mesh.vao);
            for (const buffer of mesh.buffers) gl.deleteBuffer(buffer);
        }
        this.meshes.length = 0;
        gl.deleteProgram(this.program);
        gl.getExtension("WEBGL_lose_context")?.loseContext();
    }
}
