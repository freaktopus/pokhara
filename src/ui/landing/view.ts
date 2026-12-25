/** Where the camera should go: a map point, how far away and from what angle (radians from straight down). */
export interface Flight {
  x: number;
  z: number;
  distance: number;
  polar: number;
  azimuth?: number;
  /** What the camera arrives at; decides what can move there (default: a city when closer than 50 km). */
  kind?: 'home' | 'area' | 'city';
}

/** Screen space (CSS px from each edge) taken by the interface, which the map frames itself around. */
export interface Insets {
  left: number;
  right: number;
  top: number;
  bottom: number;
}

/** What the landing controller needs from a map renderer: the 3D satellite map, or the flat fallback (R22). */
export interface MapView {
  readonly kind: '3d' | '2d';
  /** Stage-relative CSS pixel position of map point (x, z), `lift` km above the ground. False when off screen. */
  toScreen(x: number, z: number, out: { x: number; y: number }, lift?: number): boolean;
  /** Province index under a stage-relative CSS pixel point, or -1. */
  pick(px: number, py: number): number;
  /** Draws a frame with per-province hover amounts (0 rest … 1 hovered). Returns true while anything is still moving. */
  draw(hover: Float32Array, dt: number): boolean;
  /** Called when something arrives that needs a redraw (a map tile, a city). */
  onUpdate?: () => void;
  /** Over a city: lights its famous places one by one, with clouds and planes passing (3D only). */
  startShow?(city: string, places: { x: number; z: number; name: string; peak?: boolean }[], at: { x: number; z: number }): void;
  /** The lit place's screen point (stage CSS px) for its card, which place it is, and how far its card is in. */
  showFocus?(out: { x: number; y: number }): { index: number; reveal: number; ahead: boolean } | null;
  /** The place in the spotlight, if a show is running. */
  readonly showing?: string;
  /** Moves the camera. Resolves when it arrives. */
  flyTo(to: Flight, instant: boolean): Promise<void>;
  /** Back to the whole-country view. */
  home(instant: boolean): Promise<void>;
  /** Fetches, in quiet moments, what these views will show (an area to frame, or a flight), so flying there is instant. */
  prefetch?(views: (Flight | { area: [number, number, number, number] })[]): Promise<void>;
  /** Flies to frame a map area (km) in the free part of the screen, as for a province. */
  frameArea(x0: number, z0: number, x1: number, z1: number, instant: boolean): Promise<void>;
  /** Loads a playable city's close-up detail, if this view has any. */
  loadCity(id: string): Promise<void>;
  /** Camera distance in km, which decides which labels show. */
  distance(): number;
  /** The stage's size, and the space the interface takes around it (the map frames Nepal in what's left). */
  resize(width: number, height: number, insets?: Insets): void;
  /** Gives back the graphics memory while the game runs, and takes it again; the map redraws itself once it can. */
  rest?(): void;
  wake?(): void;
  /** Draw calls and triangles of the last frame, for budgets and the debug hook. */
  stats(): { calls: number; triangles: number };
}
