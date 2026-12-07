import AppLayout from '@/components/AppLayout';
import { Badge } from '@/components/ui/badge';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useI18n } from '@/lib/i18n';

type Unit = {
    path: string;
    level: 'state' | 'county' | 'payam' | 'boma';
    name: string;
    name_ar: string | null;
    parent_path: string | null;
    has_boundary: boolean;
};

const LEVELS = ['state', 'county', 'payam', 'boma'] as const;

export default function Units({ units }: { units: Unit[] }) {
    const { t } = useI18n();

    return (
        <AppLayout title={t('units.title')}>
            <div className="space-y-6">
                <p className="text-sm text-muted-foreground">{t('units.hint')}</p>
                {LEVELS.map((level) => {
                    const atLevel = units.filter((unit) => unit.level === level);

                    return (
                        <Card key={level}>
                            <CardHeader>
                                <CardTitle>{t(`units.levels.${level}`)}</CardTitle>
                                <CardDescription className="tabular-nums">{atLevel.length}</CardDescription>
                            </CardHeader>
                            <CardContent>
                                {atLevel.length === 0 ? (
                                    <p className="text-sm text-muted-foreground">{t('units.empty')}</p>
                                ) : (
                                    <Table>
                                        <TableHeader>
                                            <TableRow>
                                                <TableHead>{t('units.code')}</TableHead>
                                                <TableHead>{t('units.name_en')}</TableHead>
                                                <TableHead>{t('units.name_ar')}</TableHead>
                                                <TableHead>{t('units.parent')}</TableHead>
                                                <TableHead>{t('units.boundary')}</TableHead>
                                            </TableRow>
                                        </TableHeader>
                                        <TableBody>
                                            {atLevel.map((unit) => (
                                                <TableRow key={unit.path}>
                                                    <TableCell dir="ltr" className="text-start font-mono text-xs">
                                                        {unit.path}
                                                    </TableCell>
                                                    <TableCell dir="ltr" className="text-start">
                                                        {unit.name}
                                                    </TableCell>
                                                    <TableCell dir="rtl" className="text-start">
                                                        {unit.name_ar ?? '—'}
                                                    </TableCell>
                                                    <TableCell dir="ltr" className="text-start font-mono text-xs">
                                                        {unit.parent_path ?? '—'}
                                                    </TableCell>
                                                    <TableCell>
                                                        <Badge variant={unit.has_boundary ? 'outline' : 'secondary'}>
                                                            {t(
                                                                unit.has_boundary
                                                                    ? 'units.has_boundary'
                                                                    : 'units.no_boundary',
                                                            )}
                                                        </Badge>
                                                    </TableCell>
                                                </TableRow>
                                            ))}
                                        </TableBody>
                                    </Table>
                                )}
                            </CardContent>
                        </Card>
                    );
                })}
                <p dir="ltr" className="text-start font-mono text-xs text-muted-foreground">
                    {t('units.import_hint')}
                </p>
            </div>
        </AppLayout>
    );
}
