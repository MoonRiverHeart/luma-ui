import { image } from '@kit.ImageKit';

export const create: () => number;
export const destroy: (id: number) => void;
export const suspend: (id: number) => void;
export const safeInsets: (id: number, left: number, top: number, right: number, bottom: number) => void;
export const touch: (id: number, phase: number, finger: number, x: number, y: number) => number;
export const render: (id: number, width: number, height: number, scale: number, target: image.PixelMap) => Promise<number>;
export const delay: (id: number) => number;
export const takeImageRequest: (id: number) => number;
export const loadImage: (id: number, width: number, height: number, bytes: ArrayBuffer) => void;
