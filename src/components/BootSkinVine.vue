<script setup lang="ts">
/**
 * 3D 皮肤卡的启动加载：先读取玩家真实皮肤（含披风），再把皮肤纹理的每个像素
 * 变成 1×1×1 的 3D 小方块，从脚底一层一层往头顶像搭建筑一样垒起来。
 * 方块全部对齐后切回与首页 SkinViewer3D 完全同参的平滑皮肤模型，交接淡出无位移。
 */
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import {
    AmbientLight,
    BoxGeometry,
    Color,
    DirectionalLight,
    DynamicDrawUsage,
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
import { loadBootSkinProfile, sharedSkinProfile } from '../skinProfileCache';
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
import { SKIN_BUILD_MS, SKIN_BUILD_START_DELAY_MS } from '../splashFrameModel';

const props = withDefaults(
    defineProps<{
        /** 骨架时间表点亮 skin-model 后开始逐层搭建皮肤方块 */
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
const POP_MS = 210;
const DROP_MS = 160;
const MODEL_HEIGHT = 32;

interface VoxelCube {
    /** 相对身体部件网格中心的本地坐标与朝向（跟随 PreviewPlayer 的关节姿势） */
    pos: Vector3;
    quat: Quaternion;
    baseScale: Vector3;
    /** 静止站姿下的世界坐标：用来决定从脚底到头顶的搭建顺序 */
    restWorld: Vector3;
    appearAt: number;
    done: boolean;
    color: Color;
}

interface VoxelPart {
    group: Group;
    mesh: InstancedMesh;
    cubes: VoxelCube[];
}

let gl: WebGLRenderer | null = null;
let world: Scene | null = null;
let camera: PerspectiveCamera | null = null;
let player: PreviewPlayer | null = null;
let resize: ResizeObserver | null = null;
let alive = true;
let raf = 0;
let previous = 0;
let seconds = 0;
let distance = 50;
let skinTexture: Texture | null = null;
let capeTexture: Texture | null = null;
let remoteSkin = false;
let hasCape = false;
let currentSkinImage: HTMLImageElement | HTMLCanvasElement | null = null;
let currentCapeImage: HTMLImageElement | HTMLCanvasElement | null = null;
let appliedProfile: ProfileSkins | null = null;
let profileApplyPromise: Promise<void> | null = null;
let profileApplySeq = 0;
let stopProfileWatch: (() => void) | null = null;
let growStartAt = 0;
let growStarted = false;
let grownEmitted = false;
let buildPhaseDone = false;
let solidified = false;
let reducedInstant = false;
let grownFallbackTimer = 0;
let settleSkin: (() => void) | null = null;
let skinSettled = false;
const skinReady = new Promise<void>((resolve) => {
    settleSkin = resolve;
});
const smoothMeshes: Array<{ mesh: Mesh; layer: 'inner' | 'outer' | 'cape' }> = [];
const voxelParts: VoxelPart[] = [];
let voxelGeometry: BoxGeometry | null = null;
let voxelMaterial: MeshStandardMaterial | null = null;
const tmpMatrix = new Matrix4();
const tmpScale = new Vector3();
const tmpPos = new Vector3();
const zeroMatrix = new Matrix4().makeScale(0, 0, 0);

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

/* ---------- 基础工具 ---------- */
function texture(image: HTMLImageElement | HTMLCanvasElement): Texture {
    const value = new Texture(image);
    value.colorSpace = SRGBColorSpace;
    value.magFilter = NearestFilter;
    value.minFilter = NearestFilter;
    value.generateMipmaps = false;
    value.needsUpdate = true;
    return value;
}

function easeOutBack(u: number): number {
    const c1 = 1.70158;
    const c3 = c1 + 1;
    return 1 + c3 * Math.pow(u - 1, 3) + c1 * Math.pow(u - 1, 2);
}

function easeOutCubic(u: number): number {
    return 1 - Math.pow(1 - u, 3);
}

function clamp01(value: number): number {
    return Math.max(0, Math.min(1, value));
}

/* ---------- 从皮肤 / 披风纹理采样像素（皮肤 64×64、披风 64×32） ---------- */
function readTexturePixels(
    image: HTMLImageElement | HTMLCanvasElement,
    width: number,
    height: number
): ImageData | null {
    try {
        const canvas = document.createElement('canvas');
        canvas.width = width;
        canvas.height = height;
        const ctx = canvas.getContext('2d', { willReadFrequently: true });
        if (!ctx) return null;
        ctx.imageSmoothingEnabled = false;
        ctx.clearRect(0, 0, width, height);
        ctx.drawImage(image, 0, 0, width, height);
        return ctx.getImageData(0, 0, width, height);
    } catch {
        return null;
    }
}

/**
 * 把一个网格（BoxGeometry，UV 已按皮肤/披风图集重排）拆成逐像素的 3D 方块。
 * 每个像素方块 1×1（披风厚度减半），外表面与原模型表面严格对齐，所以整体轮廓不变。
 */
function extractVoxelCubes(
    mesh: Mesh,
    pixels: ImageData,
    atlasWidth: number,
    atlasHeight: number,
    outer: boolean,
    thicknessOverride?: number
): VoxelCube[] {
    const geometry = mesh.geometry;
    const posAttr = geometry.getAttribute('position');
    const uvAttr = geometry.getAttribute('uv');
    if (!posAttr || !uvAttr) return [];
    const scale = mesh.scale;
    const thickness = thicknessOverride ?? (outer ? 0.8 : 1.0);
    const alphaFloor = outer ? 96 : 32;
    const result: VoxelCube[] = [];

    for (let face = 0; face < 6; face += 1) {
        const corners = [0, 1, 2, 3].map((offset) => {
            const index = face * 4 + offset;
            return {
                u: uvAttr.getX(index),
                v: uvAttr.getY(index),
                p: new Vector3(
                    posAttr.getX(index) * scale.x,
                    posAttr.getY(index) * scale.y,
                    posAttr.getZ(index) * scale.z
                )
            };
        });
        let uMin = Infinity;
        let uMax = -Infinity;
        let vMin = Infinity;
        let vMax = -Infinity;
        for (const corner of corners) {
            uMin = Math.min(uMin, corner.u);
            uMax = Math.max(uMax, corner.u);
            vMin = Math.min(vMin, corner.v);
            vMax = Math.max(vMax, corner.v);
        }
        const cols = Math.round((uMax - uMin) * atlasWidth);
        const rows = Math.round((vMax - vMin) * atlasHeight);
        if (cols <= 0 || rows <= 0) continue;

        const nearest = (u: number, v: number) => {
            let best = corners[0];
            let bestDist = Infinity;
            for (const corner of corners) {
                const dist = (corner.u - u) ** 2 + (corner.v - v) ** 2;
                if (dist < bestDist) {
                    bestDist = dist;
                    best = corner;
                }
            }
            return best;
        };
        const a = nearest(uMin, vMin);
        const b = nearest(uMax, vMin);
        const c = nearest(uMin, vMax);
        const d = nearest(uMax, vMax);

        const stepU = b.p.clone().sub(a.p).divideScalar(cols);
        const stepV = c.p.clone().sub(a.p).divideScalar(rows);
        const cellWidth = stepU.length();
        const cellHeight = stepV.length();
        if (cellWidth <= 1e-5 || cellHeight <= 1e-5) continue;
        const xAxis = stepU.clone().normalize();
        let yAxis = stepV.clone().normalize();
        let normal = new Vector3().crossVectors(xAxis, yAxis).normalize();
        const faceCenter = a.p
            .clone()
            .add(b.p)
            .add(c.p)
            .add(d.p)
            .multiplyScalar(0.25);
        if (normal.dot(faceCenter) < 0) normal.negate();
        if (new Vector3().crossVectors(xAxis, yAxis).dot(normal) < 0) {
            yAxis = yAxis.clone().negate();
        }
        const basis = new Matrix4().makeBasis(xAxis, yAxis, normal);
        const quat = new Quaternion().setFromRotationMatrix(basis);

        for (let iy = 0; iy < rows; iy += 1) {
            for (let ix = 0; ix < cols; ix += 1) {
                const u = uMin + ((ix + 0.5) / cols) * (uMax - uMin);
                const v = vMin + ((iy + 0.5) / rows) * (vMax - vMin);
                const px = Math.min(atlasWidth - 1, Math.max(0, Math.floor(u * atlasWidth)));
                const py = Math.min(atlasHeight - 1, Math.max(0, Math.floor((1 - v) * atlasHeight)));
                const offset = (py * atlasWidth + px) * 4;
                const alpha = pixels.data[offset + 3];
                if (alpha < alphaFloor) continue;
                const color = new Color().setRGB(
                    pixels.data[offset] / 255,
                    pixels.data[offset + 1] / 255,
                    pixels.data[offset + 2] / 255,
                    SRGBColorSpace
                );
                const pos = a.p
                    .clone()
                    .addScaledVector(stepU, ix + 0.5)
                    .addScaledVector(stepV, iy + 0.5)
                    .addScaledVector(normal, -thickness / 2);
                result.push({
                    pos,
                    quat,
                    baseScale: new Vector3(cellWidth, cellHeight, thickness),
                    restWorld: new Vector3(),
                    appearAt: 0,
                    done: false,
                    color
                });
            }
        }
    }
    return result;
}

function disposeVoxels() {
    for (const part of voxelParts) {
        part.group.removeFromParent();
        part.mesh.dispose();
    }
    voxelParts.length = 0;
}

/**
 * 用当前皮肤重做整套像素方块，并按静止站姿下的世界高度计算每块的搭建时刻：
 * 从脚底（y=0）开始，一层一层往上，同一层沿身体外周小范围错峰，整体像搭积木一样垒到头顶。
 */
function rebuildVoxels() {
    if (!player || !world || !currentSkinImage) return;
    disposeVoxels();
    const pixels = readTexturePixels(currentSkinImage, 64, 64);
    if (!pixels) return;
    const capePixels =
        hasCape && currentCapeImage ? readTexturePixels(currentCapeImage, 64, 32) : null;
    if (!voxelGeometry) voxelGeometry = new BoxGeometry(1, 1, 1);
    if (!voxelMaterial) {
        voxelMaterial = new MeshStandardMaterial({
            color: 0xffffff,
            roughness: 0.86,
            metalness: 0
        });
    }
    for (const { mesh, layer } of smoothMeshes) {
        let cubes: VoxelCube[];
        if (layer === 'cape') {
            if (!hasCape || !capePixels) continue;
            cubes = extractVoxelCubes(mesh, capePixels, 64, 32, false, 0.5);
        } else {
            if (layer === 'outer' && !remoteSkin) continue;
            cubes = extractVoxelCubes(mesh, pixels, 64, 64, layer === 'outer');
        }
        if (!cubes.length) continue;
        const group = new Group();
        group.position.copy(mesh.position);
        mesh.parent?.add(group);
        const inst = new InstancedMesh(voxelGeometry, voxelMaterial, cubes.length);
        inst.instanceMatrix.setUsage(DynamicDrawUsage);
        inst.frustumCulled = false;
        cubes.forEach((cube, index) => {
            inst.setMatrixAt(index, zeroMatrix);
            inst.setColorAt(index, cube.color);
        });
        inst.instanceMatrix.needsUpdate = true;
        if (inst.instanceColor) inst.instanceColor.needsUpdate = true;
        group.add(inst);
        voxelParts.push({ group, mesh: inst, cubes });
    }
    // 用站姿矩阵算出每块的静止世界坐标（仅用于搭建顺序，不参与每帧渲染）
    player.pose(0, 0, 0, {});
    player.updateMatrixWorld(true);
    const worldPos = new Vector3();
    for (const part of voxelParts) {
        const matrixWorld = part.group.matrixWorld;
        for (const cube of part.cubes) {
            worldPos.copy(cube.pos).applyMatrix4(matrixWorld);
            cube.restWorld.copy(worldPos);
        }
    }
    for (const part of voxelParts) {
        for (const cube of part.cubes) {
            const heightT = clamp01(cube.restWorld.y / MODEL_HEIGHT);
            const angle = Math.atan2(cube.restWorld.x, cube.restWorld.z);
            const ring = (angle + Math.PI) / (Math.PI * 2);
            const seed =
                Math.sin(
                    (Math.round(cube.restWorld.x * 7) +
                        Math.round(cube.restWorld.y * 13) +
                        Math.round(cube.restWorld.z * 17)) *
                        12.9898
                ) * 43758.5453;
            const jitter = seed - Math.floor(seed);
            cube.appearAt =
                Math.pow(heightT, 0.94) * (SKIN_BUILD_MS - 300) +
                ring * 32 +
                jitter * 12;
            cube.done = false;
        }
    }
}

function syncVisibility() {
    const showSmooth = solidified || reducedInstant;
    for (const item of smoothMeshes) {
        if (item.layer === 'cape') {
            item.mesh.visible = showSmooth && hasCape;
        } else {
            item.mesh.visible = showSmooth
                ? item.layer === 'inner' || remoteSkin
                : false;
        }
    }
    for (const part of voxelParts) {
        part.group.visible = !showSmooth;
    }
}

function applySkinAssets(
    image: HTMLImageElement | HTMLCanvasElement,
    remote: boolean,
    variant: 'classic' | 'slim',
    capeProvided: boolean,
    capeImage: HTMLImageElement | HTMLCanvasElement | null = null
) {
    if (!player) return;
    currentSkinImage = image;
    const next = texture(image);
    const old = skinTexture;
    skinTexture = next;
    remoteSkin = remote;
    player.skin.map = next;
    player.skin.setOuterLayerVisible(remote);
    player.skin.modelType = remote && variant === 'slim' ? 'slim' : 'default';
    old?.dispose();
    if (capeProvided) {
        currentCapeImage = capeImage;
        const oldCape = capeTexture;
        if (capeImage) {
            const nextCape = texture(capeImage);
            capeTexture = nextCape;
            hasCape = true;
            player.setCape(nextCape);
        } else {
            capeTexture = null;
            hasCape = false;
            player.setCape(null);
        }
        oldCape?.dispose();
    }
    // 还没开始搭方块时，用最新皮肤＋披风重建像素方块；搭到一半到达的真皮肤留给切回平滑模型时生效
    if (!growStarted && !solidified && !reducedInstant) {
        rebuildVoxels();
    }
    syncVisibility();
}

function applyProfile(profile: ProfileSkins): Promise<void> {
    if (profile === appliedProfile) return profileApplyPromise ?? Promise.resolve();
    appliedProfile = profile;
    const seq = ++profileApplySeq;
    const run = (async () => {
        const skin = profile.skins?.[0];
        const capeUrl = profile.capes?.find((cape) => !!cape.active)?.dataUrl ?? '';
        const [skinResult, capeResult] = await Promise.all([
            (async () => {
                if (!skin?.dataUrl) return null;
                try {
                    const image = migrateLegacySkin(await loadImage(skin.dataUrl));
                    const variant: 'classic' | 'slim' =
                        skin.variant === 'slim' || detectSkinVariant(image) === 'slim'
                            ? 'slim'
                            : 'classic';
                    return { image, variant };
                } catch {
                    return null;
                }
            })(),
            (async () => {
                if (!capeUrl) return null;
                try {
                    return normalizeCape(await loadImage(capeUrl));
                } catch {
                    return null;
                }
            })()
        ]);
        if (!alive || seq !== profileApplySeq || !skinResult) return;
        applySkinAssets(skinResult.image, true, skinResult.variant, true, capeResult);
    })();
    profileApplyPromise = run;
    return run;
}

async function loadSkin() {
    try {
        try {
            const fallback = await loadFallbackSkin();
            if (!alive) return;
            applySkinAssets(fallback, false, 'classic', false);
        } catch {
            /* 真实皮肤或默认皮肤能加载其一即可 */
        }
        if (!alive) return;
        let profile: ProfileSkins | null = null;
        try {
            profile = await loadBootSkinProfile(2200);
        } catch {
            profile = null;
        }
        if (!alive) return;
        if (profile) await applyProfile(profile);
    } finally {
        if (alive) markSkinSettled();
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

function finalizeBuild() {
    for (const part of voxelParts) {
        for (let i = 0; i < part.cubes.length; i += 1) {
            const cube = part.cubes[i];
            tmpMatrix.compose(cube.pos, cube.quat, cube.baseScale);
            part.mesh.setMatrixAt(i, tmpMatrix);
            cube.done = true;
        }
        part.mesh.instanceMatrix.needsUpdate = true;
    }
    buildPhaseDone = true;
    solidified = true;
    syncVisibility();
    markGrown();
}

function updateVoxels(now: number) {
    if (!growStartAt || buildPhaseDone) return;
    const elapsed = now - growStartAt;
    if (elapsed < 0) return;
    let anyDirty = false;
    for (const part of voxelParts) {
        if (!part.group.visible) continue;
        let dirty = false;
        for (let i = 0; i < part.cubes.length; i += 1) {
            const cube = part.cubes[i];
            if (cube.done) continue;
            const age = elapsed - cube.appearAt;
            if (age <= 0) continue;
            const u = Math.min(1, age / POP_MS);
            const scaleFactor = Math.max(0, easeOutBack(u));
            const drop = (1 - easeOutCubic(Math.min(1, age / DROP_MS))) * 0.85;
            tmpPos.copy(cube.pos);
            tmpPos.y += drop;
            tmpScale.copy(cube.baseScale).multiplyScalar(scaleFactor);
            tmpMatrix.compose(tmpPos, cube.quat, tmpScale);
            part.mesh.setMatrixAt(i, tmpMatrix);
            dirty = true;
            anyDirty = true;
            if (age >= POP_MS + 10) cube.done = true;
        }
        if (dirty) part.mesh.instanceMatrix.needsUpdate = true;
    }
    if (anyDirty || elapsed >= SKIN_BUILD_MS) {
        if (elapsed >= SKIN_BUILD_MS) finalizeBuild();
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
    const spread = skinPreviewDistance(distance / INITIAL_ZOOM, 0, false);
    const pitch = skinPreviewPitch(0, 0, false);
    const yaw = skinPreviewYaw(BASE_YAW, 0, false);
    player.rotation.y = yaw;
    camera.position.set(0, 16 + Math.sin(pitch) * spread, Math.cos(pitch) * spread);
    camera.lookAt(0, 16, 0);
    updateVoxels(now);
    gl.render(world, camera);
}

function startReducedInstant() {
    reducedInstant = true;
    buildPhaseDone = true;
    solidified = true;
    syncVisibility();
    window.setTimeout(markGrown, 0);
}

function beginGrow() {
    if (growStarted || grownEmitted) return;
    growStarted = true;
    if (reduced.value) {
        startReducedInstant();
        return;
    }
    if (!gl) {
        // WebGL 不可用时仍按时间表放行，不卡住启动交接
        grownFallbackTimer = window.setTimeout(markGrown, SKIN_BUILD_START_DELAY_MS + SKIN_BUILD_MS);
        return;
    }
    void Promise.race([
        skinReady,
        new Promise<void>((resolve) => window.setTimeout(resolve, 3200))
    ]).then(() => {
        if (!alive || grownEmitted || growStartAt) return;
        growStartAt = performance.now() + SKIN_BUILD_START_DELAY_MS;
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
        // 收集平滑皮肤网格 + 披风网格（稍后隐藏，等像素方块搭完再切回来）
        player.skin.traverse((object) => {
            if (!(object instanceof Mesh)) return;
            smoothMeshes.push({
                mesh: object,
                layer: object.name === 'outer' ? 'outer' : 'inner'
            });
        });
        smoothMeshes.push({ mesh: player.cape.cape, layer: 'cape' });
        syncVisibility();
        stopProfileWatch = watch(sharedSkinProfile, (profile) => {
            if (profile && alive) void applyProfile(profile);
        });
        if (sharedSkinProfile.value) void applyProfile(sharedSkinProfile.value);
        resize = new ResizeObserver(fit);
        resize.observe(el);
        fit();
        previous = performance.now();
        raf = requestAnimationFrame(render);
        void loadSkin();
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
    profileApplySeq++;
    stopProfileWatch?.();
    cancelAnimationFrame(raf);
    window.clearTimeout(grownFallbackTimer);
    resize?.disconnect();
    disposeVoxels();
    voxelGeometry?.dispose();
    voxelMaterial?.dispose();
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