export interface ReadableImageFile { size: number; name?: string; arrayBuffer(): Promise<ArrayBuffer> }
export interface ImagePosition { marker: string; offset: number }
export interface ImageInput extends Partial<ImagePosition> { type?: string; url?: string; path?: string }
export interface ComposerImage extends Partial<ImagePosition> { id: string; name: string; mime: string; size: number; url: string }
