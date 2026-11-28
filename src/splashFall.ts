/**
 * 加载卡的"抛起—弹跳—淡出"演出。动画播完后跑。
 *
 * 纯物理，不干预姿态：
 *  - 初速度方向在 360° 里随机（每次力度、角度都不同）
 *  - 矩形四个角都参与碰撞，撞墙在接触点施加冲量，翻转是被撞出来的
 *  - 窗口四边都是边界，撞到按恢复系数反弹
 *  - 自己倒成什么样就什么样，不掰正
 * 停稳后整张卡片逐渐淡出。
 *
 * 坐标系只有一套：body.cx / body.cy 是**卡片中心在窗口里的绝对位置**。
 * 之前把"相对位移"和"窗口坐标"混着算，四周边界才会失效——卡片飞出去也不反弹。
 */

const GRAVITY = 2400;
/** 反弹恢复系数：弹两下就停 */
const RESTITUTION = 0.52;
const FRICTION = 0.6;
const SUBSTEPS = 8;
/** 慢到这个程度并持续一小会儿就算停稳，开始淡出 */
const REST_LINEAR = 34;
const REST_ANGULAR = 0.5;
const REST_HOLD = 0.22;
/** 飞行阶段最长时长；到点强制进入留存+淡出，避免卡片贴墙蹭到天荒地老 */
const FLY_MAX_MS = 2600;
/** 停稳后停留多久再开始淡出 */
const HOLD_MS = 500;
/** 淡出时长 */
const FADE_MS = 1100;

/**
 * 整段演出的总时长估算，闪屏按它决定活多久。
 * 飞行阶段最多 FLY_MAX_MS（2600），之后停留 + 淡出；再留 400ms 余量。
 */
export const FALL_LINGER_MS = 2600 + HOLD_MS + FADE_MS + 400;

interface Body {
    /** 卡片中心在窗口中的绝对位置 */
    cx: number;
    cy: number;
    angle: number;
    vx: number;
    vy: number;
    omega: number;
    halfW: number;
    halfH: number;
    /** 单位质量转动惯量 */
    inertia: number;
}

export function fallCaption(el: HTMLElement): void {
    const rect = el.getBoundingClientRect();
    if (!rect.width || !rect.height) {
        el.style.visibility = 'hidden';
        return;
    }
    const W = rect.width;
    const H = rect.height;
    // 卡片用"左上角定位 + transform 平移"来摆，所以 transform 的位移
    // = 目标中心 - 左上角基线（rect.left/top + 半宽高）。
    el.style.left = `${rect.left}px`;
    el.style.top = `${rect.top}px`;
    el.style.transform = 'none';
    el.style.transformOrigin = '50% 50%';
    el.style.willChange = 'transform, opacity';
    el.style.zIndex = '3';

    const baseCx = rect.left + W / 2;
    const baseCy = rect.top + H / 2;

    // 初速度：360° 随机方向 + 随机力度；竖直分量统一朝上，保证是"抛起"
    const theta = Math.random() * Math.PI * 2;
    const power = 460 + Math.random() * 560;
    const body: Body = {
        cx: baseCx,
        cy: baseCy,
        angle: 0,
        vx: Math.cos(theta) * power * 0.58,
        vy: -(120 + Math.abs(Math.sin(theta)) * power),
        omega: (Math.random() < 0.5 ? -1 : 1) * (1.2 + Math.random() * 3.4),
        halfW: W / 2,
        halfH: H / 2,
        inertia: (W * W + H * H) / 12
    };

    // 窗口四边（全部用绝对坐标）
    const minCx = W / 2;
    const maxCx = innerWidth - W / 2;
    const minCy = H / 2;
    const maxCy = innerHeight - H / 2;

    let restTime = 0;
    let phase: 'fly' | 'hold' | 'fade' = 'fly';
    let phaseAt = performance.now();
    let last = phaseAt;

    paint(1);
    requestAnimationFrame(step);

    function paint(alpha: number) {
        const dx = body.cx - baseCx;
        const dy = body.cy - baseCy;
        el.style.transform = `translate3d(${dx}px, ${dy}px, 0) rotate(${body.angle}rad)`;
        el.style.opacity = String(alpha);
    }

    /**
     * 四角求交 + 接触点冲量。
     * 四角都在绝对坐标里算，直接和窗口四边比较——这是边界生效的前提。
     */
    function collide() {
        const c = Math.cos(body.angle);
        const sn = Math.sin(body.angle);
        const corners: Array<[number, number]> = [
            [-body.halfW, -body.halfH],
            [body.halfW, -body.halfH],
            [body.halfW, body.halfH],
            [-body.halfW, body.halfH]
        ];
        for (const [lx, ly] of corners) {
            const rx = lx * c - ly * sn;
            const ry = lx * sn + ly * c;
            const wx = body.cx + rx;
            const wy = body.cy + ry;

            // 逐面判定：法线朝内，overlap 为穿入深度
            let nx = 0;
            let ny = 0;
            let overlap = 0;
            if (wx < 0) {
                nx = 1;
                overlap = -wx;
            } else if (wx > innerWidth) {
                nx = -1;
                overlap = wx - innerWidth;
            }
            if (wy < 0) {
                ny = 1;
                overlap = Math.max(overlap, -wy);
            } else if (wy > innerHeight) {
                ny = -1;
                overlap = Math.max(overlap, wy - innerHeight);
            }
            if (!nx && !ny) continue;

            body.cx += nx * overlap;
            body.cy += ny * overlap;

            // 接触点速度 = 平动 + ω×r
            const vpx = body.vx - body.omega * ry;
            const vpy = body.vy + body.omega * rx;
            const vn = vpx * nx + vpy * ny;
            if (vn >= 0) continue;

            // 法向冲量（r 在法线上的投影）
            const rn = rx * ny - ry * nx;
            const denom = 1 + (rn * rn) / body.inertia;
            const j = (-(1 + RESTITUTION) * vn) / denom;
            body.vx += j * nx;
            body.vy += j * ny;
            body.omega += (rx * (j * ny) - ry * (j * nx)) / body.inertia;

            // 切向摩擦，限幅到库仑摩擦
            const tx = -ny;
            const ty = nx;
            const vt = vpx * tx + vpy * ty;
            const rt = rx * ty - ry * tx;
            const denomT = 1 + (rt * rt) / body.inertia;
            let jt = -vt / denomT;
            const maxF = FRICTION * Math.abs(j);
            jt = Math.max(-maxF, Math.min(maxF, jt));
            body.vx += jt * tx;
            body.vy += jt * ty;
            body.omega += (rx * (jt * ty) - ry * (jt * tx)) / body.inertia;
        }

        // 兜底：万一旋转把整个中心推出窗口（极端角度+大力），把它拉回来
        body.cx = Math.max(minCx, Math.min(maxCx, body.cx));
        body.cy = Math.max(minCy, Math.min(maxCy, body.cy));
    }

    function step(now: number) {
        const dt = Math.min(0.05, Math.max(0.001, (now - last) / 1000));
        last = now;

        if (phase === 'fly') {
            const sdt = dt / SUBSTEPS;
            for (let i = 0; i < SUBSTEPS; i++) {
                body.vy += GRAVITY * sdt;
                // 轻微空气阻力，避免无限小幅抖动
                body.vx *= Math.exp(-0.18 * sdt);
                body.omega *= Math.exp(-0.35 * sdt);
                body.cx += body.vx * sdt;
                body.cy += body.vy * sdt;
                body.angle += body.omega * sdt;
                collide();
            }
            paint(1);
            // 停稳判定。除了"速度足够小"，还要一个硬兜底：
            // 卡片可能一直贴着墙角被重力慢慢蹭，速度永远压不到阈值以下，
            // 那样就永远不进淡出（实际出现过：7 秒后 opacity 还是 1）。
            // 所以"已经落地 + 位移很小"或"飞行时间快到上限"都算停。
            const slow = Math.hypot(body.vx, body.vy) < REST_LINEAR && Math.abs(body.omega) < REST_ANGULAR;
            const nearFloor = body.cy + body.halfH >= innerHeight - 6;
            const barelyMoving =
                Math.abs(body.vx) < REST_LINEAR * 2 && Math.abs(body.vy) < REST_LINEAR * 2;
            const timeout = now - phaseAt > FLY_MAX_MS;
            if (slow || (nearFloor && barelyMoving) || timeout) {
                restTime += dt;
                if (restTime > REST_HOLD || timeout) {
                    // 冻结姿态开始留存：歪着就歪着，不纠正
                    phase = 'hold';
                    phaseAt = now;
                }
            } else {
                restTime = 0;
            }
            requestAnimationFrame(step);
            return;
        }

        if (phase === 'hold') {
            paint(1);
            if (now - phaseAt >= HOLD_MS) {
                phase = 'fade';
                phaseAt = now;
            }
            requestAnimationFrame(step);
            return;
        }

        // 整张卡片淡出
        const t = Math.min(1, (now - phaseAt) / FADE_MS);
        paint(1 - t);
        if (t >= 1) {
            el.style.visibility = 'hidden';
            return;
        }
        requestAnimationFrame(step);
    }
}
