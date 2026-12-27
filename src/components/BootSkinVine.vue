<script setup lang="ts">
/**
 * 3D 皮肤卡的启动加载：先读取玩家真实皮肤（含披风），再让 3D 像素藤蔓从脚底
 * 沿身体螺旋往上爬；藤蔓经过的地方，3D 皮肤按像素格从前沿逐块显现，直到整个人物露出。
 * 相机 / 姿势 / 缩放与首页真实 SkinViewer3D 完全同参，交接淡出时人物位置与姿态对齐。
 */
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import {
    AmbientLight,
    BoxGeometry,
    Color,
    DirectionalLight,
    DynamicDrawUsage,
    Euler,
    Group,
    InstancedMesh,
    Matrix4,
    Mesh,
    MeshStandardMaterial,
    NearestFilter,
    PerspectiveCamera,
    Quaternion,
    Scene,
    SRGBColorSpace,
    Texture,
    Vector3,
    WebGLRenderer
} from 'three';
import type { ProfileSkins } from '@shared/types';
import { getSkinProfile } from '../api';
import { loadFallbackSkin } from '../fallbackSkin';
import {
    detectSkinVariant,
    loadImage,
    migrateLegacySkin,
    normalizeCape
} from '../skin-render';
import {
    PreviewPlayer,
    skinPreviewDistance,
    skinPreviewPitch,
    skinPreviewYaw
} from '../skinModel';
import { VINE_GROW_MS, VINE_START_DELAY_MS } from '../splashFrameModel';

const props = withDefaults(
    defineProps<{
        /** 骨架时间表点亮 skin-model 后开始藤蔓攀爬 */
        grow?: boolean;
        reducedMotion?: boolean;
    }>(),
    { grow: false, reducedMotion: false }
);
const emit = defineEmits<{
    (e: 'grown'): void;
}>();

const host = ref<HTMLDivElement | null>(null);
const reduced = computed(() => props.reducedMotion === true);

const BASE_YAW = -0.35;
const INITIAL_ZOOM = 0.86;

interface VineCube {
    pos: Vector3;
    quat: Quaternion;
    baseScale: Vector3;
    /** 相对藤蔓开始生长的毫秒数 */
    appearAt: number;
    tip: Color;
    mature: Color;
}

let gl: WebGLRenderer | null = null;
let world: Scene | null = null;
let camera: PerspectiveCamera | null = null;
let player: PreviewPlayer | null = null;
let vines: InstancedMesh | null = null;
let vinesRoot: Group | null = null;
let resize: ResizeObserver | null = null;
let alive = true;
let raf = 0;
let previous = 0;
let seconds = 0;
let distance = 50;
let skinTexture: Texture | null = null;
let capeTexture: Texture | null = null;
let skinRequest = 0;
let growStartAt = 0;
let growWasRequested = false;
let grownEmitted = false;
let reducedInstant = false;
let vineFinalized = false;
let grownFallbackTimer = 0;
let settleSkin: (() => void) | null = null;
let skinSettled = false;
const skinReady = new Promise<void>((resolve) => {
    settleSkin = resolve;
});
const revealY = { value: -2.0 };
const glow = { value: 0.0 };
const cubes: VineCube[] = [];
const tmpMatrix = new Matrix4();
const tmpScale = new Vector3();
const tmpColor = new Color();

function markSkinSettled() {
    if (skinSettled) return;
    skinSettled = true;
    settleSkin?.();
}

function markGrown() {
    if (grownEmitted) return;
    grownEmitted = true;
    window.clearTimeout(grownFallbackTimer);
    emit('grown');
}

/* ---------- 3D 场景：与 SkinViewer3D / PreviewPlayer 同参 ---------- */
function texture(image: HTMLImageElement | HTMLCanvasElement): Texture {
    const value = new Texture(image);
    value.colorSpace = SRGBColorSpace;
    value.magFilter = NearestFilter;
    value.minFilter = NearestFilter;
    value.generateMipmaps = false;
    value.needsUpdate = true;
    return value;
}

/**
 * 在皮肤材质里注入像素格显现：按世界坐标量化成像素列与像素行，
 * 只有低于藤蔓前沿的行才显示；前沿处加一圈亮绿色像素辉光。
 */
function patchSkinMaterials(target: PreviewPlayer) {
    const patched = new Set<MeshStandardMaterial>();
    target.skin.traverse((object) => {
        if (!(object instanceof Mesh)) return;
        const list = Array.isArray(object.material) ? object.material : [object.material];
        for (const material of list) {
            if (!(material instanceof MeshStandardMaterial) || patched.has(material)) continue;
            patched.add(material);
            material.onBeforeCompile = (shader) => {
                shader.uniforms.uBootVineRevealY = revealY;
                shader.uniforms.uBootVineGlow = glow;
                shader.vertexShader =
                    'varying vec3 vBootVineWorld;\n' +
                    shader.vertexShader.replace(
                        '#include <begin_vertex>',
                        '#include <begin_vertex>\n  vBootVineWorld = (modelMatrix * vec4(transformed, 1.0)).xyz;'
                    );
                shader.fragmentShader =
                    'uniform float uBootVineRevealY;\nuniform float uBootVineGlow;\nvarying vec3 vBootVineWorld;\n' +
                    shader.fragmentShader
                        .replace(
                            'void main() {',
                            `void main() {
  float bootCellX = floor(vBootVineWorld.x * 0.9 + 24.0);
  float bootCellZ = floor(vBootVineWorld.z * 0.9 + 24.0);
  float bootJitter = fract(sin(bootCellX * 12.9898 + bootCellZ * 78.233) * 43758.5453) * 2.3;
  float bootBand = floor(vBootVineWorld.y) + bootJitter;
  float bootEdge = uBootVineRevealY - bootBand;
  if (bootEdge < 0.0) discard;`
                        )
                        .replace(
                            '#include <opaque_fragment>',
                            `#include <opaque_fragment>
  gl_FragColor.rgb += vec3(0.42, 0.92, 0.5) * smoothstep(2.4, 0.0, bootEdge) * uBootVineGlow;`
                        );
            };
            material.customProgramCacheKey = () => 'wuhuicl-boot-vine-reveal-v1';
            material.needsUpdate = true;
        }
    });
}

function smoothRange(edge0: number, edge1: number, value: number): number {
    const t = Math.max(0, Math.min(1, (value - edge0) / (edge1 - edge0)));
    return t * t * (3 - 2 * t);
}

/** 贴近人物轮廓的椭圆轨道：腿窄、手臂段宽、头部收回。 */
function vineRadiusX(y: number): number {
    return 6.4 + 2.9 * smoothRange(8, 14, y) - 2.6 * smoothRange(24, 30, y);
}
function vineRadiusZ(y: number): number {
    return 4.3 + 0.9 * smoothRange(8, 16, y);
}

function mulberry32(seed: number): () => number {
    let a = seed;
    return () => {
        a |= 0;
        a = (a + 0x6d2b79f5) | 0;
        let t = Math.imul(a ^ (a >>> 15), 1 | a);
        t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
        return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
}

function buildVineCubes(): VineCube[] {
    const rng = mulberry32(20261227);
    const result: VineCube[] = [];
    const stemTip = new Color('#d8ff93');
    const leafTip = new Color('#ecffbf');

    const addVine = (opts: {
        phase: number;
        turns: number;
        startY: number;
        endY: number;
        count: number;
        delay: number;
        radiusScale: number;
        leafEvery: number;
    }) => {
        for (let i = 0; i < opts.count; i += 1) {
            const t = opts.count > 1 ? i / (opts.count - 1) : 0;
            const y = opts.startY + (opts.endY - opts.startY) * t;
            const theta = opts.phase + opts.turns * Math.PI * 2 * t + Math.sin(t * 9 + opts.phase) * 0.08;
            const rx = vineRadiusX(y) * opts.radiusScale + Math.sin(i * 1.3 + opts.phase) * 0.22;
            const rz = vineRadiusZ(y) * opts.radiusScale + Math.cos(i * 1.7 + opts.phase) * 0.16;
            const appearAt = opts.delay + t * (VINE_GROW_MS - 190);
            const pos = new Vector3(Math.sin(theta) * rx, y, Math.cos(theta) * rz);
            const size = 1.08 + 0.26 * Math.abs(Math.sin(i * 1.9 + opts.phase * 2));
            const quat = new Quaternion().setFromEuler(
                new Euler(
                    (rng() - 0.5) * 0.55,
                    theta + i * 0.37,
                    (rng() - 0.5) * 0.5,
                    'XYZ'
                )
            );
            const mature = new Color().setHSL(
                0.365 + rng() * 0.04,
                0.52 + rng() * 0.15,
                0.21 + rng() * 0.1
            );
            result.push({
                pos,
                quat,
                baseScale: new Vector3(size, size, size),
                appearAt,
                tip: stemTip.clone(),
                mature
            });

            if (i > 1 && i < opts.count - 2 && i % opts.leafEvery === opts.leafEvery - 2) {
                const side = (i / opts.leafEvery) % 2 > 0.5 ? 1 : -1;
                const leafTheta = theta + side * 0.62;
                const leafRx = vineRadiusX(y) * opts.radiusScale * 1.12;
                const leafRz = vineRadiusZ(y) * opts.radiusScale * 1.14;
                const leafSize = 1.55 + rng() * 0.5;
                const leafQuat = new Quaternion().setFromEuler(
                    new Euler(side * 0.32, leafTheta, side * 0.72, 'XYZ')
                );
                const leafMature = new Color().setHSL(
                    0.275 + rng() * 0.05,
                    0.6 + rng() * 0.15,
                    0.37 + rng() * 0.1
                );
                result.push({
                    pos: new Vector3(
                        Math.sin(leafTheta) * leafRx,
                        y + 0.45,
                        Math.cos(leafTheta) * leafRz
                    ),
                    quat: leafQuat,
                    baseScale: new Vector3(leafSize * 1.28, leafSize * 0.34, leafSize * 0.82),
                    appearAt: appearAt + 55,
                    tip: leafTip.clone(),
                    mature: leafMature
                });
            }
        }
    };

    // 三条不同相位/方向/高度的藤蔓，像素叶穿插其间
    addVine({
        phase: -0.4,
        turns: 1.45,
        startY: 0.25,
        endY: 35.2,
        count: 44,
        delay: 0,
        radiusScale: 1,
        leafEvery: 5
    });
    addVine({
        phase: 2.75,
        turns: -1.2,
        startY: 0.45,
        endY: 33.4,
        count: 38,
        delay: 70,
        radiusScale: 1.09,
        leafEvery: 6
    });
    addVine({
        phase: 1.35,
        turns: 1.78,
        startY: 0.9,
        endY: 28.8,
        count: 31,
        delay: 135,
        radiusScale: 0.93,
        leafEvery: 4
    });
    return result;
}

function buildVines() {
    if (!world) return;
    cubes.length = 0;
    cubes.push(...buildVineCubes());
    const geometry = new BoxGeometry(1, 1, 1);
    const material = new MeshStandardMaterial({
        color: 0xffffff,
        roughness: 0.56,
        metalness: 0.02,
        emissive: new Color(0x0b2314),
        emissiveIntensity: 0.4
    });
    const mesh = new InstancedMesh(geometry, material, cubes.length);
    mesh.instanceMatrix.setUsage(DynamicDrawUsage);
    mesh.frustumCulled = false;
    const zero = new Matrix4().makeScale(0, 0, 0);
    cubes.forEach((cube, index) => {
        mesh.setMatrixAt(index, zero);
        mesh.setColorAt(index, cube.mature);
    });
    mesh.instanceMatrix.needsUpdate = true;
    if (mesh.instanceColor) mesh.instanceColor.needsUpdate = true;
    const root = new Group();
    root.rotation.y = BASE_YAW;
    root.add(mesh);
    world.add(root);
    vines = mesh;
    vinesRoot = root;
}

function applySkin(
    image: HTMLImageElement | HTMLCanvasElement,
    remote: boolean,
    variant: 'classic' | 'slim'
) {
    if (!player) return;
    const next = texture(image);
    const old = skinTexture;
    skinTexture = next;
    player.skin.map = next;
    player.skin.setOuterLayerVisible(remote);
    player.skin.modelType = remote && variant === 'slim' ? 'slim' : 'default';
    old?.dispose();
}

async function loadSkin() {
    const request = ++skinRequest;
    try {
        try {
            const fallback = await loadFallbackSkin();
            if (!alive || request !== skinRequest) return;
            applySkin(fallback, false, 'classic');
        } catch {
            /* 真实皮肤或默认皮肤能加载其一即可 */
        }
        let profile: ProfileSkins | null = null;
        try {
            profile = await getSkinProfile(false);
        } catch {
            profile = null;
        }
        if (!alive || request !== skinRequest) return;
        const skin = profile?.skins?.[0];
        if (skin?.dataUrl) {
            try {
                const image = migrateLegacySkin(await loadImage(skin.dataUrl));
                if (!alive || request !== skinRequest) return;
                const variant =
                    skin.variant === 'slim' || detectSkinVariant(image) === 'slim'
                        ? 'slim'
                        : 'classic';
                applySkin(image, true, variant);
            } catch {
                /* 保留默认皮肤 */
            }
        }
        const capeUrl = profile?.capes?.find((cape) => !!cape.active)?.dataUrl ?? '';
        if (capeUrl && player) {
            try {
                const image = normalizeCape(await loadImage(capeUrl));
                if (!alive || request !== skinRequest) return;
                const next = texture(image);
                const old = capeTexture;
                capeTexture = next;
                player.setCape(next);
                old?.dispose();
            } catch {
                /* 披风失败不影响皮肤 */
            }
        }
    } finally {
        markSkinSettled();
    }
}

function fit() {
    const el = host.value;
    if (!el || !gl || !camera || !el.clientWidth || !el.clientHeight) return;
    gl.setSize(el.clientWidth, el.clientHeight);
    camera.aspect = el.clientWidth / el.clientHeight;
    camera.updateProjectionMatrix();
    distance = Math.max(20, 10 / camera.aspect) / Math.tan((camera.fov * Math.PI) / 360);
}

function easeOutBack(u: number): number {
    const c1 = 1.70158;
    const c3 = c1 + 1;
    return 1 + c3 * Math.pow(u - 1, 3) + c1 * Math.pow(u - 1, 2);
}

function finalizeVines() {
    if (!vines) return;
    for (let i = 0; i < cubes.length; i += 1) {
        const cube = cubes[i];
        tmpMatrix.compose(cube.pos, cube.quat, cube.baseScale);
        vines.setMatrixAt(i, tmpMatrix);
        vines.setColorAt(i, cube.mature);
    }
    vines.instanceMatrix.needsUpdate = true;
    if (vines.instanceColor) vines.instanceColor.needsUpdate = true;
    vineFinalized = true;
}

function updateVines(now: number) {
    if (!vines || vineFinalized) return;
    if (reducedInstant) {
        revealY.value = 44;
        glow.value = 0;
        if (vinesRoot) vinesRoot.visible = false;
        finalizeVines();
        return;
    }
    if (!growStartAt) return;
    const elapsed = now - growStartAt;
    if (elapsed < 0) return;
    const p = Math.max(0, Math.min(1, elapsed / VINE_GROW_MS));
    const eased = p * p * (3 - 2 * p);
    revealY.value = -2 + eased * 44;
    glow.value = p < 1 ? 1 : 0;
    for (let i = 0; i < cubes.length; i += 1) {
        const cube = cubes[i];
        const age = elapsed - cube.appearAt;
        let scaleFactor = 0;
        if (age > 0) {
            const u = Math.min(1, age / 230);
            scaleFactor = Math.max(0, easeOutBack(u));
        }
        tmpScale.copy(cube.baseScale).multiplyScalar(scaleFactor);
        tmpMatrix.compose(cube.pos, cube.quat, tmpScale);
        vines.setMatrixAt(i, tmpMatrix);
        const matureMix = Math.max(0, Math.min(1, (age - 35) / 250));
        const smoothMix = matureMix * matureMix * (3 - 2 * matureMix);
        tmpColor.copy(cube.tip).lerp(cube.mature, smoothMix);
        vines.setColorAt(i, tmpColor);
    }
    vines.instanceMatrix.needsUpdate = true;
    if (vines.instanceColor) vines.instanceColor.needsUpdate = true;
    if (p >= 1) {
        revealY.value = 44;
        glow.value = 0;
        finalizeVines();
        markGrown();
    }
}

function render(now: number) {
    if (!alive || !gl || !world || !camera || !player) return;
    raf = requestAnimationFrame(render);
    const dt = Math.min(0.05, Math.max(0, (now - previous) / 1000));
    previous = now;
    const walking = reduced.value ? 0 : 1;
    if (walking) seconds += dt;
    player.pose(seconds, walking, BASE_YAW, {});
    if (vinesRoot) vinesRoot.rotation.y = BASE_YAW;
    const spread = skinPreviewDistance(distance / INITIAL_ZOOM, 0, false);
    const pitch = skinPreviewPitch(0, 0, false);
    const yaw = skinPreviewYaw(BASE_YAW, 0, false);
    player.rotation.y = yaw;
    camera.position.set(0, 16 + Math.sin(pitch) * spread, Math.cos(pitch) * spread);
    camera.lookAt(0, 16, 0);
    updateVines(now);
    gl.render(world, camera);
}

function startReducedInstant() {
    reducedInstant = true;
    revealY.value = 44;
    glow.value = 0;
    if (vinesRoot) vinesRoot.visible = false;
    if (vines) finalizeVines();
    window.setTimeout(markGrown, 0);
}

function beginGrow() {
    if (growWasRequested || grownEmitted) return;
    growWasRequested = true;
    if (reduced.value) {
        startReducedInstant();
        return;
    }
    if (!gl) {
        // WebGL 不可用时仍按时间表放行，不卡住启动交接
        grownFallbackTimer = window.setTimeout(markGrown, VINE_START_DELAY_MS + VINE_GROW_MS);
        return;
    }
    void Promise.race([
        skinReady,
        new Promise<void>((resolve) => window.setTimeout(resolve, 480))
    ]).then(() => {
        if (!alive || grownEmitted || growStartAt) return;
        growStartAt = performance.now() + VINE_START_DELAY_MS;
    });
}

watch(
    () => [props.grow, props.reducedMotion] as const,
    ([grow]) => {
        if (grow) beginGrow();
    },
    { immediate: true }
);

onMounted(() => {
    const el = host.value;
    if (!el) {
        markSkinSettled();
        window.setTimeout(markGrown, 0);
        return;
    }
    try {
        gl = new WebGLRenderer({ alpha: true, antialias: true });
        gl.setPixelRatio(Math.min(devicePixelRatio || 1, 2));
        gl.setClearColor(0, 0);
        gl.domElement.style.display = 'block';
        el.appendChild(gl.domElement);
        world = new Scene();
        camera = new PerspectiveCamera(45, 1, 0.5);
        player = new PreviewPlayer();
        const ambient = new AmbientLight(0xffffff, 2);
        world.add(player, ambient);
        const keyLight = new DirectionalLight(0xffffff, 1);
        keyLight.position.set(-15, 30, 50);
        world.add(keyLight);
        patchSkinMaterials(player);
        buildVines();
        resize = new ResizeObserver(fit);
        resize.observe(el);
        fit();
        previous = performance.now();
        raf = requestAnimationFrame(render);
        void loadSkin();
        if (reducedInstant) startReducedInstant();
    } catch {
        gl?.dispose();
        gl = null;
        markSkinSettled();
        if (props.grow) {
            grownFallbackTimer = window.setTimeout(markGrown, 400);
        }
    }
});

onBeforeUnmount(() => {
    alive = false;
    cancelAnimationFrame(raf);
    window.clearTimeout(grownFallbackTimer);
    resize?.disconnect();
    if (vines) {
        vines.geometry.dispose();
        (vines.material as MeshStandardMaterial).dispose();
    }
    player?.dispose();
    skinTexture?.dispose();
    capeTexture?.dispose();
    gl?.dispose();
    gl?.forceContextLoss();
    gl?.domElement.remove();
    markSkinSettled();
});
</script>

<template>
    <div ref="host" class="boot-skin-vine" aria-hidden="true"></div>
</template>

<style scoped>
.boot-skin-vine {
    position: absolute;
    inset: 0;
    z-index: 1;
    pointer-events: none;
}
.boot-skin-vine :deep(canvas) {
    display: block;
}
</style>