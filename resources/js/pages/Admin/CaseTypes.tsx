import AppLayout from '@/components/AppLayout';
import type { CaseType } from '@/components/cases/types';
import { Badge } from '@/components/ui/badge';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useI18n } from '@/lib/i18n';

function Roles({ codes }: { codes: string[] }) {
    return (
        <div className="flex flex-wrap gap-1">
            {codes.map((code) => (
                <Badge key={code} variant="outline" className="font-mono">
                    {code}
                </Badge>
            ))}
        </div>
    );
}

export default function CaseTypes({ caseTypes, guards }: { caseTypes: CaseType[]; guards: string[] }) {
    const { t, locale } = useI18n();

    return (
        <AppLayout title={t('case_types.title')}>
            <div className="space-y-6">
                <p className="text-sm text-muted-foreground">{t('case_types.hint')}</p>
                {caseTypes.map((caseType) => (
                    <Card key={`${caseType.code}-${caseType.version}`}>
                        <CardHeader>
                            <CardTitle>{locale.lang === 'ar' ? caseType.name_ar : caseType.name_en}</CardTitle>
                            <CardDescription className="flex flex-wrap items-center gap-x-4 gap-y-1">
                                <span dir="ltr" className="font-mono text-xs">
                                    {caseType.code} · v{caseType.version}
                                </span>
                                <span className="flex items-center gap-1">
                                    {t('case_types.officers')} <Roles codes={caseType.officers} />
                                </span>
                                <span className="flex items-center gap-1">
                                    {t('case_types.approvers')} <Roles codes={caseType.approvers} />
                                </span>
                            </CardDescription>
                        </CardHeader>
                        <CardContent>
                            <Table>
                                <TableHeader>
                                    <TableRow>
                                        <TableHead className="w-10">#</TableHead>
                                        <TableHead>{t('case_types.step')}</TableHead>
                                        <TableHead>{t('case_types.roles')}</TableHead>
                                        <TableHead>{t('case_types.deadline')}</TableHead>
                                        <TableHead>{t('case_types.guards')}</TableHead>
                                    </TableRow>
                                </TableHeader>
                                <TableBody>
                                    {caseType.steps.map((step) => (
                                        <TableRow key={step.position}>
                                            <TableCell className="tabular-nums">{step.position}</TableCell>
                                            <TableCell>{t(`cases.step_names.${step.step}`)}</TableCell>
                                            <TableCell>
                                                <Roles codes={step.roles} />
                                            </TableCell>
                                            <TableCell className="tabular-nums">
                                                {step.deadline_days} {t('case_types.days')}
                                            </TableCell>
                                            <TableCell className="whitespace-normal">
                                                {step.guards.length === 0 ? (
                                                    <span className="text-muted-foreground">—</span>
                                                ) : (
                                                    <div className="flex flex-wrap gap-1">
                                                        {step.guards.map((guard) => (
                                                            <Badge key={guard} variant="secondary">
                                                                {t(`case_types.guard_names.${guard}`)}
                                                            </Badge>
                                                        ))}
                                                    </div>
                                                )}
                                            </TableCell>
                                        </TableRow>
                                    ))}
                                </TableBody>
                            </Table>
                        </CardContent>
                    </Card>
                ))}
                <Card>
                    <CardHeader>
                        <CardTitle>{t('case_types.registry')}</CardTitle>
                    </CardHeader>
                    <CardContent>
                        <dl className="grid gap-3 sm:grid-cols-2">
                            {guards.map((guard) => (
                                <div key={guard}>
                                    <dt className="text-sm font-medium">{t(`case_types.guard_names.${guard}`)}</dt>
                                    <dd className="text-sm text-muted-foreground">
                                        {t(`case_types.guard_rules.${guard}`)}
                                    </dd>
                                </div>
                            ))}
                        </dl>
                    </CardContent>
                </Card>
            </div>
        </AppLayout>
    );
}
