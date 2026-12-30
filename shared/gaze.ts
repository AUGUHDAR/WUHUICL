/** 开屏动画历史配置类型（仅保留设置契约所需字段）。 */
export interface GazeRect {
    x: number;
    y: number;
    width: number;
    height: number;
}

export interface GazeFrame {
    id: string;
    left: boolean;
    right: boolean;
    holdMs: number;
}

export interface GazeSettings {
    version: 3;
    faceKey: string;
    region: GazeRect;
    frames: GazeFrame[];
    custom?: boolean;
}

export type SplashAnimationMode = 'tiles' | 'gaze';
