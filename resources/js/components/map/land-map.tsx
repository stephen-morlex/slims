import 'maplibre-gl/dist/maplibre-gl.css';

import {
    AttributionControl,
    FullscreenControl,
    Map as MapLibreMap,
    Marker,
    NavigationControl,
    Popup,
    ScaleControl,
    setWorkerUrl,
    type ExpressionSpecification,
    type LayerSpecification,
    type MapGeoJSONFeature,
    type SourceSpecification,
    type StyleSpecification,
} from 'maplibre-gl';
import workerUrl from 'maplibre-gl/dist/maplibre-gl-worker.mjs?url';
import { useEffect, useRef, useState } from 'react';

import {
    LAND_USE_COLOURS,
    LAYER_COLOURS,
    type Background,
    type Bounds,
    type Imagery,
    type LayerKey,
    type MapSelection,
} from '@/components/map/layers';

setWorkerUrl(workerUrl);

const SOURCE_LAYERS: Record<LayerKey, string> = {
    parcels: 'parcels',
    admin_units: 'admin_units',
    zoning: 'zoning',
    protected: 'protected',
};

const TILE_PATHS: Record<LayerKey, string> = {
    parcels: 'parcels',
    admin_units: 'admin-units',
    zoning: 'zoning',
    protected: 'protected',
};

/** Which drawn layers belong to each toggle; the first is the one clicked to select a feature. */
const MAP_LAYERS: Record<LayerKey, string[]> = {
    parcels: ['parcels-fill', 'parcels-line', 'parcels-selected'],
    protected: ['protected-fill', 'protected-line'],
    zoning: ['zoning-fill', 'zoning-line', 'zoning-line-proposed'],
    admin_units: ['admin-units-fill', 'admin-units-line', 'admin-units-line-boma'],
};

const PICK_ORDER: LayerKey[] = ['parcels', 'protected', 'zoning', 'admin_units'];

const landUseColour = [
    'match',
    ['get', 'land_use'],
    ...Object.entries(LAND_USE_COLOURS).flat(),
    '#9ca3af',
] as unknown as ExpressionSpecification;

function style(props: LandMapProps): StyleSpecification {
    const query = (layer: LayerKey) => (layer === 'zoning' && props.zoningOn ? `?on=${props.zoningOn}` : '');
    const tiles = (layer: LayerKey) => [
        `${window.location.origin}/map/tiles/${TILE_PATHS[layer]}/{z}/{x}/{y}${query(layer)}`,
    ];
    const vector = (layer: LayerKey, minzoom = 0): SourceSpecification => ({
        type: 'vector',
        tiles: tiles(layer),
        minzoom,
        maxzoom: props.maxZoom,
    });
    const visibility = (layer: LayerKey) => (props.visible[layer] ? 'visible' : 'none');

    const sources: Record<string, SourceSpecification> = {
        parcels: vector('parcels', props.parcelsFromZoom),
        admin_units: vector('admin_units'),
        zoning: vector('zoning'),
        protected: vector('protected'),
    };
    const layers: LayerSpecification[] = [
        { id: 'background', type: 'background', paint: { 'background-color': '#f5f5f0' } },
    ];

    const onImagery = props.imagery !== null && props.background !== 'plain';
    if (props.imagery) {
        sources.satellite = {
            type: 'raster',
            tiles: [props.imagery.satellite],
            tileSize: 256,
            maxzoom: 19,
            attribution: props.imagery.attribution,
        };
        layers.push({
            id: 'satellite',
            type: 'raster',
            source: 'satellite',
            layout: { visibility: onImagery ? 'visible' : 'none' },
        });
    }

    layers.push(
        {
            id: 'admin-units-fill',
            type: 'fill',
            source: 'admin_units',
            'source-layer': SOURCE_LAYERS.admin_units,
            layout: { visibility: visibility('admin_units') },
            paint: { 'fill-color': LAYER_COLOURS.admin_units, 'fill-opacity': 0 },
        },
        {
            id: 'zoning-fill',
            type: 'fill',
            source: 'zoning',
            'source-layer': SOURCE_LAYERS.zoning,
            layout: { visibility: visibility('zoning') },
            paint: { 'fill-color': landUseColour, 'fill-opacity': 0.25 },
        },
        {
            id: 'zoning-line',
            type: 'line',
            source: 'zoning',
            'source-layer': SOURCE_LAYERS.zoning,
            layout: { visibility: visibility('zoning') },
            filter: ['!=', ['get', 'plan_status'], 'proposed'],
            paint: { 'line-color': landUseColour, 'line-width': 1.5 },
        },
        {
            id: 'zoning-line-proposed',
            type: 'line',
            source: 'zoning',
            'source-layer': SOURCE_LAYERS.zoning,
            layout: { visibility: visibility('zoning') },
            filter: ['==', ['get', 'plan_status'], 'proposed'],
            paint: { 'line-color': landUseColour, 'line-width': 1.5, 'line-dasharray': [3, 2] },
        },
        {
            id: 'protected-fill',
            type: 'fill',
            source: 'protected',
            'source-layer': SOURCE_LAYERS.protected,
            layout: { visibility: visibility('protected') },
            paint: {
                'fill-color': ['case', ['==', ['get', 'rule'], 'block'], '#dc2626', '#d97706'],
                'fill-opacity': 0.3,
            },
        },
        {
            id: 'protected-line',
            type: 'line',
            source: 'protected',
            'source-layer': SOURCE_LAYERS.protected,
            layout: { visibility: visibility('protected') },
            paint: {
                'line-color': ['case', ['==', ['get', 'rule'], 'block'], '#b91c1c', '#b45309'],
                'line-width': 1.5,
            },
        },
        {
            id: 'admin-units-line',
            type: 'line',
            source: 'admin_units',
            'source-layer': SOURCE_LAYERS.admin_units,
            layout: { visibility: visibility('admin_units') },
            filter: ['!=', ['get', 'level'], 'boma'],
            paint: {
                'line-color': LAYER_COLOURS.admin_units,
                'line-width': ['match', ['get', 'level'], 'state', 2.5, 'county', 2, 1.25],
            },
        },
        {
            id: 'admin-units-line-boma',
            type: 'line',
            source: 'admin_units',
            'source-layer': SOURCE_LAYERS.admin_units,
            layout: { visibility: visibility('admin_units') },
            filter: ['==', ['get', 'level'], 'boma'],
            paint: { 'line-color': LAYER_COLOURS.admin_units, 'line-width': 1, 'line-dasharray': [2, 2] },
        },
        {
            id: 'parcels-fill',
            type: 'fill',
            source: 'parcels',
            'source-layer': SOURCE_LAYERS.parcels,
            layout: { visibility: visibility('parcels') },
            paint: {
                'fill-color': ['case', ['==', ['get', 'status'], 'in_conflict'], '#dc2626', LAYER_COLOURS.parcels],
                'fill-opacity': 0.18,
            },
        },
        {
            id: 'parcels-line',
            type: 'line',
            source: 'parcels',
            'source-layer': SOURCE_LAYERS.parcels,
            layout: { visibility: visibility('parcels') },
            paint: {
                'line-color': ['case', ['==', ['get', 'status'], 'in_conflict'], '#b91c1c', '#1d4ed8'],
                'line-width': 1,
            },
        },
        {
            id: 'parcels-selected',
            type: 'line',
            source: 'parcels',
            'source-layer': SOURCE_LAYERS.parcels,
            layout: { visibility: visibility('parcels') },
            filter: ['==', ['get', 'id'], props.selectedParcel ?? ''],
            paint: { 'line-color': '#0f172a', 'line-width': 3 },
        },
    );

    props.imagery?.labels.forEach((url, index) => {
        sources[`labels-${index}`] = { type: 'raster', tiles: [url], tileSize: 256, maxzoom: 19 };
        layers.push({
            id: `labels-${index}`,
            type: 'raster',
            source: `labels-${index}`,
            layout: { visibility: props.background === 'hybrid' ? 'visible' : 'none' },
        });
    });

    const spec: StyleSpecification = { version: 8, sources, layers };
    for (const [id, property, value] of contrast(onImagery)) {
        const layer = layers.find((candidate) => candidate.id === id) as { paint?: Record<string, unknown> };
        layer.paint = { ...layer.paint, [property]: value };
    }

    return spec;
}

/** Brighter outlines over imagery, where the plain map's dark blue and grey lines disappear. */
type PaintProperty = Parameters<MapLibreMap['setPaintProperty']>[1];
type PaintValue = Parameters<MapLibreMap['setPaintProperty']>[2];

function contrast(onImagery: boolean): [string, PaintProperty, PaintValue][] {
    return [
        [
            'parcels-line',
            'line-color',
            [
                'case',
                ['==', ['get', 'status'], 'in_conflict'],
                onImagery ? '#f87171' : '#b91c1c',
                onImagery ? '#fde047' : '#1d4ed8',
            ],
        ],
        ['parcels-line', 'line-width', onImagery ? 1.75 : 1],
        ['parcels-fill', 'fill-opacity', onImagery ? 0.1 : 0.18],
        ['parcels-selected', 'line-color', onImagery ? '#22d3ee' : '#0f172a'],
        ['admin-units-line', 'line-color', onImagery ? '#ffffff' : LAYER_COLOURS.admin_units],
        ['admin-units-line-boma', 'line-color', onImagery ? '#ffffff' : LAYER_COLOURS.admin_units],
    ];
}

/** A line naming what is under the pointer. */
function hoverText(feature: MapGeoJSONFeature, dir: 'ltr' | 'rtl'): string {
    const value = (key: string) => (feature.properties[key] ? String(feature.properties[key]) : '');
    switch (feature.layer.id) {
        case 'parcels-fill':
            return [value('id').slice(0, 8), value('payam'), value('boma')].filter(Boolean).join(' · ');
        case 'protected-fill':
            return (dir === 'rtl' && value('name_ar')) || value('name');
        default:
            return value('label');
    }
}

function selection(feature: MapGeoJSONFeature): MapSelection | null {
    const layer = PICK_ORDER.find((key) => MAP_LAYERS[key][0] === feature.layer.id);
    return layer ? { layer, properties: feature.properties } : null;
}

export type LandMapProps = {
    extent: Bounds;
    focus: { bounds: Bounds; key: number } | null;
    visible: Record<LayerKey, boolean>;
    imagery: Imagery | null;
    background: Background;
    parcelsFromZoom: number;
    maxZoom: number;
    dir: 'ltr' | 'rtl';
    selectedParcel: string | null;
    onSelect: (selection: MapSelection | null) => void;
    onZoom: (zoom: number) => void;
    noWebGl: string;
    /** A point the officer searched for, marked with a pin. */
    pin?: [number, number] | null;
    /** Show only the zoning in force on this date (YYYY-MM-DD). */
    zoningOn?: string;
};

/** The MapLibre map; loaded only after the page has painted, since MapLibre alone outweighs the page budget. */
export default function LandMap(props: LandMapProps) {
    const container = useRef<HTMLDivElement>(null);
    const map = useRef<MapLibreMap | null>(null);
    const [ready, setReady] = useState(false);
    const [failed, setFailed] = useState(false);
    const latest = useRef(props);
    latest.current = props;

    useEffect(() => {
        if (!container.current) {
            return;
        }
        const start = latest.current;
        let created: MapLibreMap;
        try {
            created = new MapLibreMap({
                container: container.current,
                style: style(start),
                bounds: start.focus?.bounds ?? start.extent,
                fitBoundsOptions: { padding: 32, maxZoom: 17 },
                maxZoom: 20,
                attributionControl: false,
            });
        } catch {
            setFailed(true);
            return;
        }
        const corner = start.dir === 'rtl' ? 'top-left' : 'top-right';
        created.addControl(new NavigationControl({ showCompass: false }), corner);
        created.addControl(new FullscreenControl(), corner);
        created.addControl(new ScaleControl({ unit: 'metric' }), start.dir === 'rtl' ? 'bottom-right' : 'bottom-left');
        created.addControl(
            new AttributionControl({ compact: true }),
            start.dir === 'rtl' ? 'bottom-left' : 'bottom-right',
        );

        const clickable = PICK_ORDER.map((key) => MAP_LAYERS[key][0]);
        created.on('load', () => {
            // The container may have settled to its size only after the map was made...
            created.resize();
            if (start.focus) {
                created.fitBounds(start.focus.bounds, { padding: 64, maxZoom: 16, animate: false });
            }
            setReady(true);
            latest.current.onZoom(created.getZoom());
        });
        created.on('moveend', () => latest.current.onZoom(created.getZoom()));
        created.on('click', (event) => {
            const layers = clickable.filter((id) => created.getLayoutProperty(id, 'visibility') !== 'none');
            const features = created.queryRenderedFeatures(event.point, { layers });
            const picked = PICK_ORDER.map((key) =>
                features.find((feature) => feature.layer.id === MAP_LAYERS[key][0]),
            ).find(Boolean);
            latest.current.onSelect(picked ? selection(picked) : null);
        });
        const tooltip = new Popup({ closeButton: false, closeOnClick: false, offset: 12 });
        created.on('mousemove', (event) => {
            const layers = ['parcels-fill', 'protected-fill', 'zoning-fill'].filter(
                (id) => created.getLayoutProperty(id, 'visibility') !== 'none',
            );
            const feature = created.queryRenderedFeatures(event.point, { layers })[0];
            created.getCanvas().style.cursor = feature ? 'pointer' : '';
            if (!feature) {
                tooltip.remove();
                return;
            }
            const text = document.createElement('div');
            text.dir = latest.current.dir;
            text.className = 'text-xs font-medium text-neutral-900';
            text.textContent = hoverText(feature, latest.current.dir);
            tooltip.setLngLat(event.lngLat).setDOMContent(text).addTo(created);
        });
        created.getCanvas().addEventListener('mouseleave', () => tooltip.remove());
        const observer = new ResizeObserver(() => created.resize());
        observer.observe(container.current);
        map.current = created;

        return () => {
            observer.disconnect();
            created.remove();
            map.current = null;
        };
    }, []);

    useEffect(() => {
        if (!ready || !map.current) {
            return;
        }
        for (const [key, ids] of Object.entries(MAP_LAYERS) as [LayerKey, string[]][]) {
            for (const id of ids) {
                map.current.setLayoutProperty(id, 'visibility', props.visible[key] ? 'visible' : 'none');
            }
        }
    }, [ready, props.visible]);

    useEffect(() => {
        const current = map.current;
        if (!ready || !current || !props.imagery) {
            return;
        }
        const onImagery = props.background !== 'plain';
        current.setLayoutProperty('satellite', 'visibility', onImagery ? 'visible' : 'none');
        props.imagery.labels.forEach((_, index) =>
            current.setLayoutProperty(
                `labels-${index}`,
                'visibility',
                props.background === 'hybrid' ? 'visible' : 'none',
            ),
        );
        for (const [id, property, value] of contrast(onImagery)) {
            current.setPaintProperty(id, property, value);
        }
    }, [ready, props.background, props.imagery]);

    useEffect(() => {
        if (ready && map.current) {
            map.current.setFilter('parcels-selected', ['==', ['get', 'id'], props.selectedParcel ?? '']);
        }
    }, [ready, props.selectedParcel]);

    useEffect(() => {
        if (!ready || !map.current || !props.pin) {
            return;
        }
        const marker = new Marker({ color: '#e11d48' }).setLngLat(props.pin).addTo(map.current);
        return () => {
            marker.remove();
        };
    }, [ready, props.pin]);

    useEffect(() => {
        if (props.focus && map.current) {
            map.current.fitBounds(props.focus.bounds, { padding: 64, maxZoom: 16 });
        }
    }, [props.focus]);

    if (failed) {
        return <p className="p-6 text-sm text-muted-foreground">{props.noWebGl}</p>;
    }

    return <div ref={container} className="size-full" dir="ltr" />;
}
