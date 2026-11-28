import type { BootPoint, BootState } from '@shared/startup';
import type { SplashReveal } from '@shared/gaze';

export interface SplashController {
    setState(state: BootState): void;
    setPointer(point: BootPoint): void;
    reveal(payload: SplashReveal): void;
    dispose(): void;
}
