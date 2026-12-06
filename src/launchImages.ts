import { BUILTIN_LAUNCH_IMAGES } from '@shared/launchImages';
import bed from './assets/launch/bed.webp';
import lava from './assets/launch/lava.webp';
import villagers from './assets/launch/villagers.webp';
import creeper from './assets/launch/creeper.webp';
import diamond from './assets/launch/diamond.webp';
import pig from './assets/launch/pig.webp';

const sources: Record<string, string> = {
    'bed.webp': bed,
    'lava.webp': lava,
    'villagers.webp': villagers,
    'creeper.webp': creeper,
    'diamond.webp': diamond,
    'pig.webp': pig
};
export const builtInLaunchImages = BUILTIN_LAUNCH_IMAGES.map((image) => ({
    ...image,
    src: sources[image.file]
}));
