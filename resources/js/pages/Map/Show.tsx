import { Link } from '@inertiajs/react';
import { Eye, EyeOff, Search, X } from 'lucide-react';
import { lazy, Suspense, useEffect, useState } from 'react';

import AppLayout from '@/components/AppLayout';
import {
    BACKGROUNDS,
    LAYER_COLOURS,
    LAYER_KEYS,
    type Background,
    type Bounds,
    type Imagery,
    type LayerKey,
    type MapSelection,
} from '@/components/map/layers';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Skeleton } from '@/components/ui/skeleton';
import { useI18n } from '@/lib/i18n';

const LandMap = lazy(() => import('@/components/map/land-map'));

const SQUARE_METRES_PER_FEDDAN = 4200.83;

type ParcelHit = {
    id: string;
    land_class: string;
    status: 'recorded' | 'in_conflict';
    county: string;
    payam: string;
    boma: string | null;
    area_m2: number;
    holder: string | null;
    distance_m: number | null;
    west: number;
    south: number;
    east: number;
    north: number;
};

const BACKGROUND_KEY = 'slims.map.background';

/** The background the officer chose last time on this device; hybrid the first time. */
function storedBackground(): Background {
    const stored = typeof window === 'undefined' ? null : window.localStorage.getItem(BACKGROUND_KEY);
    return BACKGROUNDS.find((background) => background === stored) ?? 'hybrid';
}

const boundsOf = (hit: ParcelHit): Bounds => [hit.west, hit.south, hit.east, hit.north];

/** Parcels matching the search box, fetched a moment after the officer stops typing. */
function useParcelSearch(text: string) {
    const [hits, setHits] = useState<ParcelHit[]>([]);
    const [point, setPoint] = useState<[number, number] | null>(null);
    const [searching, setSearching] = useState(false);

    useEffect(() => {
        if (text.trim().length < 2) {
            setHits([]);
            setPoint(null);
            return;
        }
        const controller = new AbortController();
        const timer = setTimeout(async () => {
            setSearching(true);
            try {
                const response = await fetch(`/map/parcels?q=${encodeURIComponent(text.trim())}`, {
                    headers: { Accept: 'application/json' },
                    signal: controller.signal,
                });
                const result: { point: [number, number] | null; parcels: ParcelHit[] } = response.ok
                    ? await response.json()
                    : { point: null, parcels: [] };
                setHits(result.parcels);
                setPoint(result.point);
            } catch {
                // A newer search replaced this one...
            } finally {
                setSearching(false);
            }
        }, 300);

        return () => {
            clearTimeout(timer);
            controller.abort();
        };
    }, [text]);

    return { hits, point, searching };
}

export default function Show({
    extent,
    focus: initialFocus,
    imagery,
    parcelsFromZoom,
    maxZoom,
}: {
    extent: Bounds;
    focus: ParcelHit | null;
    imagery: Imagery | null;
    parcelsFromZoom: number;
    maxZoom: number;
}) {
    const { t, locale } = useI18n();
    const [text, setText] = useState('');
    const { hits, point, searching } = useParcelSearch(text);
    const [visible, setVisible] = useState<Record<LayerKey, boolean>>({
        parcels: true,
        protected: true,
        zoning: true,
        admin_units: true,
    });
    const [focus, setFocus] = useState(initialFocus ? { bounds: boundsOf(initialFocus), key: 0 } : null);
    const [selected, setSelected] = useState<MapSelection | null>(
        initialFocus ? { layer: 'parcels', properties: initialFocus } : null,
    );
    const [zoom, setZoom] = useState(0);
    const [background, setBackground] = useState<Background>(storedBackground);

    function chooseBackground(next: Background) {
        setBackground(next);
        window.localStorage.setItem(BACKGROUND_KEY, next);
    }
    const selectedParcel = selected?.layer === 'parcels' ? String(selected.properties.id) : null;

    useEffect(() => {
        if (point) {
            const [lon, lat] = point;
            setFocus({ bounds: [lon - 0.0015, lat - 0.0015, lon + 0.0015, lat + 0.0015], key: Date.now() });
        }
    }, [point]);

    function choose(hit: ParcelHit) {
        setFocus({ bounds: boundsOf(hit), key: Date.now() });
        setSelected({ layer: 'parcels', properties: hit });
    }

    return (
        <AppLayout title={t('map.title')}>
            <div className="grid gap-4 lg:grid-cols-[20rem_1fr]">
                <div className="space-y-4">
                    <Card>
                        <CardHeader>
                            <CardTitle>{t('map.search')}</CardTitle>
                        </CardHeader>
                        <CardContent className="space-y-3">
                            <div className="relative">
                                <Search className="pointer-events-none absolute start-2.5 top-2.5 size-4 text-muted-foreground" />
                                <Input
                                    type="search"
                                    value={text}
                                    onChange={(event) => setText(event.target.value)}
                                    placeholder={t('map.search_hint')}
                                    aria-label={t('map.search')}
                                    className="ps-8"
                                />
                            </div>
                            {searching && <p className="text-sm text-muted-foreground">{t('map.searching')}</p>}
                            {!searching && text.trim().length >= 2 && hits.length === 0 && (
                                <p className="text-sm text-muted-foreground">{t('map.no_results')}</p>
                            )}
                            {hits.length > 0 && (
                                <ul className="max-h-64 space-y-1 overflow-y-auto">
                                    {hits.map((hit) => (
                                        <li key={hit.id}>
                                            <Button
                                                variant={hit.id === selectedParcel ? 'secondary' : 'ghost'}
                                                className="h-auto w-full flex-col items-start gap-0.5 py-2 text-start"
                                                onClick={() => choose(hit)}
                                            >
                                                <span className="text-sm">{hit.holder ?? t('map.no_holder')}</span>
                                                <span className="text-xs font-normal text-muted-foreground">
                                                    <span dir="ltr" className="font-mono">
                                                        {hit.id.slice(0, 8)}
                                                    </span>
                                                    {' · '}
                                                    {[hit.payam, hit.boma].filter(Boolean).join(' / ')}
                                                    {hit.distance_m !== null &&
                                                        ` · ${Math.round(hit.distance_m).toLocaleString(locale.lang)} ${t('parcel.metres')}`}
                                                </span>
                                            </Button>
                                        </li>
                                    ))}
                                </ul>
                            )}
                        </CardContent>
                    </Card>

                    <Card>
                        <CardHeader>
                            <CardTitle>{t('map.layers')}</CardTitle>
                        </CardHeader>
                        <CardContent className="space-y-1">
                            {imagery && (
                                <div
                                    className="mb-3 grid grid-cols-3 gap-1 rounded-md bg-muted p-1"
                                    role="group"
                                    aria-label={t('map.background')}
                                >
                                    {BACKGROUNDS.map((option) => (
                                        <Button
                                            key={option}
                                            size="sm"
                                            variant="ghost"
                                            aria-pressed={background === option}
                                            className="aria-pressed:bg-background aria-pressed:shadow-sm"
                                            onClick={() => chooseBackground(option)}
                                        >
                                            {t(`map.backgrounds.${option}`)}
                                        </Button>
                                    ))}
                                </div>
                            )}
                            {LAYER_KEYS.map((key) => (
                                <Button
                                    key={key}
                                    variant="ghost"
                                    aria-pressed={visible[key]}
                                    className="w-full justify-start gap-2 font-normal aria-[pressed=false]:text-muted-foreground"
                                    onClick={() => setVisible({ ...visible, [key]: !visible[key] })}
                                >
                                    <span
                                        className="size-3 shrink-0 rounded-sm"
                                        style={{
                                            backgroundColor: visible[key] ? LAYER_COLOURS[key] : 'transparent',
                                            outline: `1px solid ${LAYER_COLOURS[key]}`,
                                        }}
                                    />
                                    <span className="flex-1 text-start">{t(`map.layer.${key}`)}</span>
                                    {visible[key] ? <Eye /> : <EyeOff />}
                                </Button>
                            ))}
                            {visible.parcels && zoom > 0 && zoom < parcelsFromZoom && (
                                <p className="text-xs text-muted-foreground">{t('map.parcels_zoom_hint')}</p>
                            )}
                        </CardContent>
                    </Card>

                    <Selection selection={selected} onClear={() => setSelected(null)} />
                </div>

                <Card className="h-[calc(100svh-9rem)] min-h-96 overflow-hidden p-0">
                    <Suspense
                        fallback={
                            <Skeleton className="flex size-full items-center justify-center rounded-none text-sm text-muted-foreground">
                                {t('map.loading')}
                            </Skeleton>
                        }
                    >
                        <LandMap
                            extent={extent}
                            focus={focus}
                            visible={visible}
                            imagery={imagery}
                            background={background}
                            parcelsFromZoom={parcelsFromZoom}
                            maxZoom={maxZoom}
                            dir={locale.dir}
                            selectedParcel={selectedParcel}
                            onSelect={setSelected}
                            onZoom={setZoom}
                            pin={point}
                            noWebGl={t('map.no_webgl')}
                        />
                    </Suspense>
                </Card>
            </div>
        </AppLayout>
    );
}

/** What was clicked or found, in the officer's language. */
function Selection({ selection, onClear }: { selection: MapSelection | null; onClear: () => void }) {
    const { t, locale } = useI18n();

    if (!selection) {
        return (
            <Card>
                <CardHeader>
                    <CardTitle>{t('map.selected')}</CardTitle>
                    <CardDescription>{t('map.none_selected')}</CardDescription>
                </CardHeader>
            </Card>
        );
    }

    const value = (key: string) => {
        const raw = selection.properties[key];
        return raw === null || raw === undefined || raw === '' ? null : String(raw);
    };
    const localName = () => (locale.lang === 'ar' ? (value('name_ar') ?? value('name')) : value('name'));
    const area = (squareMetres: number) =>
        `${(squareMetres / SQUARE_METRES_PER_FEDDAN).toLocaleString(locale.lang, { maximumFractionDigits: 2 })} ${t('parcel.feddans')}`;

    const rows: [string, string | null][] = [];
    let title = t(`map.layer.${selection.layer}`);
    let badge: { text: string; destructive: boolean } | null = null;

    switch (selection.layer) {
        case 'parcels':
            title = `${t('parcel.title')} ${value('id')?.slice(0, 8)}`;
            rows.push(
                [t('map.holder'), value('holder')],
                [t('parcel.location'), [value('county'), value('payam'), value('boma')].filter(Boolean).join(' / ')],
                [t('parcel.land_class'), t(`map.land_classes.${value('land_class')}`)],
                [t('parcel.area'), area(Number(selection.properties.area_m2))],
            );
            badge = { text: t(`parcel.${value('status')}`), destructive: value('status') === 'in_conflict' };
            break;
        case 'admin_units':
            title = localName() ?? title;
            rows.push([t('map.level'), t(`map.levels.${value('level')}`)]);
            break;
        case 'zoning':
            title = value('label') ?? title;
            rows.push(
                [t('map.layer.zoning'), t(`zoning.land_uses.${value('land_use')}`)],
                [t('map.plan'), value('plan_name')],
            );
            badge = { text: t(`map.plan_status.${value('plan_status')}`), destructive: false };
            break;
        case 'protected':
            title = localName() ?? title;
            rows.push([t('protected.kind'), t(`protected.kinds.${value('kind')}`)]);
            badge = { text: t(`protected.rules.${value('rule')}`), destructive: value('rule') === 'block' };
            break;
    }

    return (
        <Card>
            <CardHeader>
                <div className="flex items-start justify-between gap-2">
                    <div className="space-y-1">
                        <CardDescription>{t(`map.layer.${selection.layer}`)}</CardDescription>
                        <CardTitle>{title}</CardTitle>
                    </div>
                    <Button variant="ghost" size="icon" onClick={onClear} aria-label={t('map.clear')}>
                        <X />
                    </Button>
                </div>
                {selection.layer === 'parcels' && (
                    <CardDescription dir="ltr" className="text-start font-mono text-xs break-all">
                        {value('id')}
                    </CardDescription>
                )}
            </CardHeader>
            <CardContent className="space-y-3">
                {badge && <Badge variant={badge.destructive ? 'destructive' : 'outline'}>{badge.text}</Badge>}
                <dl className="space-y-2 text-sm">
                    {rows
                        .filter(([, text]) => text)
                        .map(([label, text]) => (
                            <div key={label}>
                                <dt className="text-muted-foreground">{label}</dt>
                                <dd>{text}</dd>
                            </div>
                        ))}
                </dl>
                {selection.layer === 'parcels' && (
                    <Button variant="outline" size="sm" render={<Link href={`/parcels/${value('id')}`} />}>
                        {t('map.open_parcel')}
                    </Button>
                )}
            </CardContent>
        </Card>
    );
}
