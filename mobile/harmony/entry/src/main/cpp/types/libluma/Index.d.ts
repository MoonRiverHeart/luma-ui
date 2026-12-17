export const create: () => number;
export const destroy: (id: number) => void;
export const suspend: (id: number) => void;
export const safeInsets: (id: number, left: number, top: number, right: number, bottom: number) => void;
export const touch: (id: number, phase: number, finger: number, x: number, y: number) => number;
export const render: (id: number, width: number, height: number, scale: number) => ArrayBuffer | undefined;
export const delay: (id: number) => number;
