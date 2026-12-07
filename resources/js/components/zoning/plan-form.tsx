import { useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import { FieldError } from '@/components/field-error';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Textarea } from '@/components/ui/textarea';
import { useI18n } from '@/lib/i18n';

type State = { path: string; name: string };

type ZoneInput = { land_use: string; label: string; boundary_wkt: string };

const emptyZone = (): ZoneInput => ({ land_use: 'residential', label: '', boundary_wkt: '' });

/** The plan form; loaded only for approvers, after the page has painted. */
export default function PlanForm({ states, landUses }: { states: State[]; landUses: string[] }) {
    const { t } = useI18n();
    const { data, setData, post, processing, errors } = useForm({
        name: '',
        jurisdiction_path: states[0]?.path ?? '',
        effective_from: '',
        gazette_ref: '',
        zones: [emptyZone()],
    });
    const fieldErrors = errors as Record<string, string | undefined>;

    function setZone(index: number, change: Partial<ZoneInput>) {
        setData(
            'zones',
            data.zones.map((zone, at) => (at === index ? { ...zone, ...change } : zone)),
        );
    }

    function submit(event: FormEvent) {
        event.preventDefault();
        post('/zoning-plans');
    }

    return (
        <form onSubmit={submit} className="space-y-6">
            <Card>
                <CardHeader>
                    <CardTitle>{t('zoning.details')}</CardTitle>
                    <CardDescription>{t('zoning.new_hint')}</CardDescription>
                </CardHeader>
                <CardContent className="grid gap-4 sm:grid-cols-2">
                    <div className="space-y-2">
                        <Label htmlFor="name">{t('zoning.name')}</Label>
                        <Input
                            id="name"
                            value={data.name}
                            onChange={(event) => setData('name', event.target.value)}
                            required
                        />
                        <FieldError message={errors.name} />
                    </div>
                    <div className="space-y-2">
                        <Label htmlFor="jurisdiction_path">{t('zoning.state')}</Label>
                        <Select
                            value={data.jurisdiction_path}
                            onValueChange={(value) => value && setData('jurisdiction_path', value)}
                        >
                            <SelectTrigger id="jurisdiction_path" className="w-full">
                                <SelectValue />
                            </SelectTrigger>
                            <SelectContent>
                                {states.map((state) => (
                                    <SelectItem key={state.path} value={state.path}>
                                        {state.name}
                                    </SelectItem>
                                ))}
                            </SelectContent>
                        </Select>
                        <FieldError message={errors.jurisdiction_path} />
                    </div>
                    <div className="space-y-2">
                        <Label htmlFor="effective_from">{t('zoning.effective_from')}</Label>
                        <Input
                            id="effective_from"
                            type="date"
                            dir="ltr"
                            value={data.effective_from}
                            onChange={(event) => setData('effective_from', event.target.value)}
                            required
                        />
                        <FieldError message={errors.effective_from} />
                    </div>
                    <div className="space-y-2">
                        <Label htmlFor="gazette_ref">{t('zoning.gazette_ref')}</Label>
                        <Input
                            id="gazette_ref"
                            value={data.gazette_ref}
                            onChange={(event) => setData('gazette_ref', event.target.value)}
                            required
                        />
                        <FieldError message={errors.gazette_ref} />
                    </div>
                </CardContent>
            </Card>

            <Card>
                <CardHeader>
                    <CardTitle>{t('zoning.zones')}</CardTitle>
                </CardHeader>
                <CardContent className="space-y-6">
                    {data.zones.map((zone, index) => (
                        <fieldset key={index} className="grid gap-4 rounded-md border p-4 sm:grid-cols-2">
                            <div className="space-y-2">
                                <Label htmlFor={`land_use_${index}`}>{t('zoning.land_use')}</Label>
                                <Select
                                    value={zone.land_use}
                                    onValueChange={(value) => value && setZone(index, { land_use: value })}
                                >
                                    <SelectTrigger id={`land_use_${index}`} className="w-full">
                                        <SelectValue>{t(`zoning.land_uses.${zone.land_use}`)}</SelectValue>
                                    </SelectTrigger>
                                    <SelectContent>
                                        {landUses.map((landUse) => (
                                            <SelectItem key={landUse} value={landUse}>
                                                {t(`zoning.land_uses.${landUse}`)}
                                            </SelectItem>
                                        ))}
                                    </SelectContent>
                                </Select>
                                <FieldError message={fieldErrors[`zones.${index}.land_use`]} />
                            </div>
                            <div className="space-y-2">
                                <Label htmlFor={`label_${index}`}>{t('zoning.label')}</Label>
                                <Input
                                    id={`label_${index}`}
                                    value={zone.label}
                                    onChange={(event) => setZone(index, { label: event.target.value })}
                                    required
                                />
                                <FieldError message={fieldErrors[`zones.${index}.label`]} />
                            </div>
                            <div className="space-y-2 sm:col-span-2">
                                <Label htmlFor={`boundary_${index}`}>{t('zoning.boundary')}</Label>
                                <Textarea
                                    id={`boundary_${index}`}
                                    dir="ltr"
                                    rows={3}
                                    className="font-mono text-xs"
                                    value={zone.boundary_wkt}
                                    onChange={(event) => setZone(index, { boundary_wkt: event.target.value })}
                                    required
                                />
                                <FieldError message={fieldErrors[`zones.${index}.boundary_wkt`]} />
                            </div>
                            {data.zones.length > 1 && (
                                <div className="sm:col-span-2">
                                    <Button
                                        type="button"
                                        variant="outline"
                                        size="sm"
                                        onClick={() =>
                                            setData(
                                                'zones',
                                                data.zones.filter((_, at) => at !== index),
                                            )
                                        }
                                    >
                                        {t('zoning.remove_zone')}
                                    </Button>
                                </div>
                            )}
                        </fieldset>
                    ))}
                    <FieldError message={errors.zones} />
                    <div className="flex flex-wrap gap-2">
                        <Button
                            type="button"
                            variant="outline"
                            onClick={() => setData('zones', [...data.zones, emptyZone()])}
                        >
                            {t('zoning.add_zone')}
                        </Button>
                        <Button type="submit" disabled={processing}>
                            {t('zoning.submit')}
                        </Button>
                    </div>
                </CardContent>
            </Card>
        </form>
    );
}
