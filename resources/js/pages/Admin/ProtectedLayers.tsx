import { Link } from '@inertiajs/react';

import AppLayout from '@/components/AppLayout';
import { Badge } from '@/components/ui/badge';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useI18n } from '@/lib/i18n';

type Layer = {
    code: string;
    kind: string;
    name: string;
    name_ar: string | null;
    rule: 'block' | 'escalate';
    buffer_m: number;
    area_m2: number;
};

type Case = {
    id: number;
    parcel_id: string;
    layer_code: string;
    layer_kind: string;
    layer_name: string;
    overlap_m2: number;
    created_at: string;
};

export default function ProtectedLayers({ layers, cases }: { layers: Layer[]; cases: Case[] }) {
    const { t } = useI18n();

    return (
        <AppLayout title={t('protected.title')}>
            <div className="space-y-6">
                <p className="text-sm text-muted-foreground">{t('protected.hint')}</p>
                <Card>
                    <CardHeader>
                        <CardTitle>{t('protected.cases')}</CardTitle>
                        <CardDescription className="tabular-nums">{cases.length}</CardDescription>
                    </CardHeader>
                    <CardContent>
                        {cases.length === 0 ? (
                            <p className="text-sm text-muted-foreground">{t('protected.no_cases')}</p>
                        ) : (
                            <Table>
                                <TableHeader>
                                    <TableRow>
                                        <TableHead>{t('protected.parcel')}</TableHead>
                                        <TableHead>{t('protected.layer')}</TableHead>
                                        <TableHead>{t('protected.overlap')}</TableHead>
                                        <TableHead>{t('protected.since')}</TableHead>
                                    </TableRow>
                                </TableHeader>
                                <TableBody>
                                    {cases.map((item) => (
                                        <TableRow key={item.id}>
                                            <TableCell dir="ltr" className="text-start font-mono text-xs">
                                                <Link href={`/parcels/${item.parcel_id}`} className="underline">
                                                    {item.parcel_id}
                                                </Link>
                                            </TableCell>
                                            <TableCell>
                                                <div>{item.layer_name}</div>
                                                <div className="text-xs text-muted-foreground">
                                                    {t(`protected.kinds.${item.layer_kind}`)}
                                                </div>
                                            </TableCell>
                                            <TableCell className="tabular-nums">
                                                {Math.round(item.overlap_m2).toLocaleString()}
                                            </TableCell>
                                            <TableCell dir="ltr" className="text-start text-xs">
                                                {item.created_at}
                                            </TableCell>
                                        </TableRow>
                                    ))}
                                </TableBody>
                            </Table>
                        )}
                    </CardContent>
                </Card>
                <Card>
                    <CardHeader>
                        <CardTitle>{t('protected.layers')}</CardTitle>
                        <CardDescription className="tabular-nums">{layers.length}</CardDescription>
                    </CardHeader>
                    <CardContent>
                        {layers.length === 0 ? (
                            <p className="text-sm text-muted-foreground">{t('protected.no_layers')}</p>
                        ) : (
                            <Table>
                                <TableHeader>
                                    <TableRow>
                                        <TableHead>{t('protected.code')}</TableHead>
                                        <TableHead>{t('protected.kind')}</TableHead>
                                        <TableHead>{t('protected.name_en')}</TableHead>
                                        <TableHead>{t('protected.name_ar')}</TableHead>
                                        <TableHead>{t('protected.rule')}</TableHead>
                                        <TableHead>{t('protected.buffer')}</TableHead>
                                        <TableHead>{t('protected.area')}</TableHead>
                                    </TableRow>
                                </TableHeader>
                                <TableBody>
                                    {layers.map((layer) => (
                                        <TableRow key={layer.code}>
                                            <TableCell dir="ltr" className="text-start font-mono text-xs">
                                                {layer.code}
                                            </TableCell>
                                            <TableCell>{t(`protected.kinds.${layer.kind}`)}</TableCell>
                                            <TableCell dir="ltr" className="text-start">
                                                {layer.name}
                                            </TableCell>
                                            <TableCell dir="rtl" className="text-start">
                                                {layer.name_ar ?? '—'}
                                            </TableCell>
                                            <TableCell>
                                                <Badge variant={layer.rule === 'block' ? 'destructive' : 'secondary'}>
                                                    {t(`protected.rules.${layer.rule}`)}
                                                </Badge>
                                            </TableCell>
                                            <TableCell className="tabular-nums">{layer.buffer_m || '—'}</TableCell>
                                            <TableCell className="tabular-nums">
                                                {(layer.area_m2 / 10_000).toFixed(2)}
                                            </TableCell>
                                        </TableRow>
                                    ))}
                                </TableBody>
                            </Table>
                        )}
                    </CardContent>
                </Card>
                <p dir="ltr" className="text-start font-mono text-xs text-muted-foreground">
                    {t('protected.import_hint')}
                </p>
            </div>
        </AppLayout>
    );
}
