import { useForm } from '@inertiajs/react';
import { Fragment, type FormEvent } from 'react';

import AppLayout from '@/components/AppLayout';
import { FieldError } from '@/components/field-error';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useI18n } from '@/lib/i18n';

interface RuleSetRow {
    id: number;
    version: number | null;
    status: string;
    effective_from: string;
    gazette_ref: string;
    decision_id: string | null;
}

interface Props {
    current: { version: number; values: Record<string, number> };
    ruleSets: RuleSetRow[];
    parameters: string[];
}

const STATUS_VARIANTS: Record<string, 'default' | 'secondary' | 'destructive' | 'outline'> = {
    published: 'default',
    proposed: 'secondary',
    rejected: 'destructive',
};

export default function Index({ current, ruleSets, parameters }: Props) {
    const { t } = useI18n();
    const time = (value: string) => new Date(value).toLocaleString(document.documentElement.lang, { timeZone: 'UTC' });

    return (
        <AppLayout title={t('rule_sets.title')}>
            <div className="space-y-6">
                <Card>
                    <CardHeader>
                        <CardTitle>{t('rule_sets.in_force').replace('{version}', String(current.version))}</CardTitle>
                    </CardHeader>
                    <CardContent>
                        <dl className="grid gap-x-6 gap-y-2 text-sm sm:grid-cols-2">
                            {Object.entries(current.values).map(([key, value]) => (
                                <div key={key} className="flex justify-between gap-4 border-b py-1">
                                    <dt dir="ltr" className="font-mono text-xs text-muted-foreground">
                                        {key}
                                    </dt>
                                    <dd className="tabular-nums">{value}</dd>
                                </div>
                            ))}
                        </dl>
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader>
                        <CardTitle>{t('rule_sets.versions')}</CardTitle>
                    </CardHeader>
                    <CardContent>
                        <Table>
                            <TableHeader>
                                <TableRow>
                                    <TableHead>{t('rule_sets.version')}</TableHead>
                                    <TableHead>{t('rule_sets.status')}</TableHead>
                                    <TableHead>{t('rule_sets.effective')}</TableHead>
                                    <TableHead>{t('rule_sets.gazette')}</TableHead>
                                </TableRow>
                            </TableHeader>
                            <TableBody>
                                {ruleSets.map((ruleSet) => (
                                    <Fragment key={ruleSet.id}>
                                        <TableRow>
                                            <TableCell className="tabular-nums">
                                                {ruleSet.version ?? t('rule_sets.proposal')}
                                            </TableCell>
                                            <TableCell>
                                                <Badge variant={STATUS_VARIANTS[ruleSet.status] ?? 'outline'}>
                                                    {t(`rule_sets.statuses.${ruleSet.status}`)}
                                                </Badge>
                                            </TableCell>
                                            <TableCell className="tabular-nums">
                                                {time(ruleSet.effective_from)}
                                            </TableCell>
                                            <TableCell dir="auto" className="rtl:text-right">
                                                {ruleSet.gazette_ref}
                                            </TableCell>
                                        </TableRow>
                                        {ruleSet.status === 'proposed' && ruleSet.decision_id && (
                                            <TableRow className="hover:bg-transparent">
                                                <TableCell colSpan={4} className="whitespace-normal">
                                                    <Decide decisionId={ruleSet.decision_id} />
                                                </TableCell>
                                            </TableRow>
                                        )}
                                    </Fragment>
                                ))}
                            </TableBody>
                        </Table>
                    </CardContent>
                </Card>

                <Propose parameters={parameters} current={current.values} />
            </div>
        </AppLayout>
    );
}

function Decide({ decisionId }: { decisionId: string }) {
    const { t } = useI18n();
    const { data, setData, post, processing, errors } = useForm({ approve: true, reasons: '' });

    function submit(event: FormEvent) {
        event.preventDefault();
        post(`/decisions/${decisionId}/outcome`);
    }

    return (
        <form onSubmit={submit} className="space-y-1">
            <div className="flex flex-wrap items-center gap-2">
                <NativeSelect
                    aria-label={t('rule_sets.outcome')}
                    size="sm"
                    wrapperClassName="w-32"
                    value={data.approve ? 'approve' : 'reject'}
                    onChange={(event) => setData('approve', event.target.value === 'approve')}
                >
                    <NativeSelectOption value="approve">{t('rule_sets.approve')}</NativeSelectOption>
                    <NativeSelectOption value="reject">{t('rule_sets.reject')}</NativeSelectOption>
                </NativeSelect>
                <Input
                    aria-label={t('rule_sets.reasons')}
                    placeholder={t('rule_sets.reasons')}
                    value={data.reasons}
                    onChange={(event) => setData('reasons', event.target.value)}
                    className="h-8 min-w-48 flex-1"
                />
                <Button type="submit" size="sm" disabled={processing}>
                    {t('rule_sets.decide')}
                </Button>
            </div>
            <FieldError message={errors.reasons} />
        </form>
    );
}

function Propose({ parameters, current }: { parameters: string[]; current: Record<string, number> }) {
    const { t } = useI18n();
    const { data, setData, post, processing, errors } = useForm({
        effective_from: '',
        gazette_ref: '',
        values: Object.fromEntries(parameters.map((key) => [key, current[key] ?? 0])),
    });

    function submit(event: FormEvent) {
        event.preventDefault();
        post('/rule-sets');
    }

    return (
        <Card>
            <CardHeader>
                <CardTitle>{t('rule_sets.propose')}</CardTitle>
                <CardDescription>{t('rule_sets.propose_hint')}</CardDescription>
            </CardHeader>
            <CardContent>
                <form onSubmit={submit} className="grid gap-4 sm:grid-cols-2">
                    <div className="space-y-2">
                        <Label htmlFor="effective_from">{t('rule_sets.effective_from')}</Label>
                        <Input
                            id="effective_from"
                            dir="ltr"
                            placeholder="2027-01-01T00:00:00Z"
                            value={data.effective_from}
                            onChange={(event) => setData('effective_from', event.target.value)}
                        />
                        <FieldError message={errors.effective_from} />
                    </div>
                    <div className="space-y-2">
                        <Label htmlFor="gazette_ref">{t('rule_sets.gazette')}</Label>
                        <Input
                            id="gazette_ref"
                            dir="auto"
                            value={data.gazette_ref}
                            onChange={(event) => setData('gazette_ref', event.target.value)}
                        />
                        <FieldError message={errors.gazette_ref} />
                    </div>
                    {parameters.map((key) => (
                        <div key={key} className="space-y-2">
                            <Label htmlFor={`value-${key}`} dir="ltr" className="font-mono text-xs">
                                {key}
                            </Label>
                            <Input
                                id={`value-${key}`}
                                type="number"
                                step="any"
                                dir="ltr"
                                value={String(data.values[key])}
                                onChange={(event) =>
                                    setData('values', { ...data.values, [key]: Number(event.target.value) })
                                }
                            />
                        </div>
                    ))}
                    <div className="sm:col-span-2">
                        <Button type="submit" disabled={processing}>
                            {t('rule_sets.submit')}
                        </Button>
                    </div>
                </form>
            </CardContent>
        </Card>
    );
}
