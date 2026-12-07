/** The map viewer's layers and colours, kept apart from MapLibre so the page can use them before the map loads. */

export type LayerKey = 'parcels' | 'admin_units' | 'zoning' | 'protected';

/** West, south, east, north. */
export type Bounds = [number, number, number, number];

/** The satellite tiles and the label tiles laid over them in the hybrid view. */
export type Imagery = { satellite: string; labels: string[]; attribution: string };

export type Background = 'plain' | 'satellite' | 'hybrid';

export const BACKGROUNDS: Background[] = ['hybrid', 'satellite', 'plain'];

export type MapSelection = { layer: LayerKey; properties: Record<string, string | number | boolean | null> };

export const LAYER_KEYS: LayerKey[] = ['parcels', 'protected', 'zoning', 'admin_units'];

export const LAND_USE_COLOURS: Record<string, string> = {
    residential: '#f59e0b',
    commercial: '#ef4444',
    industrial: '#7c3aed',
    mixed_use: '#ec4899',
    agricultural: '#84cc16',
    pastoral: '#a3a33a',
    forest: '#15803d',
    conservation: '#0d9488',
    public_facilities: '#0ea5e9',
    open_space: '#22c55e',
};

export const LAYER_COLOURS: Record<LayerKey, string> = {
    parcels: '#2563eb',
    admin_units: '#475569',
    zoning: '#f59e0b',
    protected: '#dc2626',
};
