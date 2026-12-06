import { useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import { FieldError } from '@/components/field-error';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Textarea } from '@/components/ui/textarea';
import { useI18n } from '@/lib/i18n';

const METHODS = ['sketch', 'handheld_gps', 'imagery', 'precise'];

/** A new survey of the parcel; loaded only for surveyors, after the page has painted. */
export default function UpgradeForm({ parcelId }: { parcelId: string }) {
    const { t } = useI18n();
    const { data, setData, post, processing, errors, reset } = useForm({
        survey_method: 'handheld_gps',
        accuracy_m: '',
        boundary_wkt: '',
        reason: '',
    });

    function submit(event: FormEvent) {
        event.preventDefault();
        post(`/parcels/${parcelId}/surveys`, { preserveScroll: true, onSuccess: () => reset() });
    }

    return (
        <form onSubmit={submit} className="grid gap-4 sm:grid-cols-2">
            <div className="space-y-2">
                <Label htmlFor="survey_method">{t('parcel.method')}</Label>
                <Select value={data.survey_method} onValueChange={(value) => value && setData('survey_method', value)}>
                    <SelectTrigger id="survey_method" className="w-full">
                        <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                        {METHODS.map((value) => (
                            <SelectItem key={value} value={value}>
                                {t(`parcel.methods.${value}`)}
                            </SelectItem>
                        ))}
                    </SelectContent>
                </Select>
                <FieldError message={errors.survey_method} />
            </div>
            <div className="space-y-2">
                <Label htmlFor="accuracy_m">{t('parcel.accuracy_m')}</Label>
                <Input
                    id="accuracy_m"
                    type="number"
                    min={0}
                    step="0.01"
                    dir="ltr"
                    value={data.accuracy_m}
                    onChange={(event) => setData('accuracy_m', event.target.value)}
                />
                <FieldError message={errors.accuracy_m} />
            </div>
            <div className="space-y-2 sm:col-span-2">
                <Label htmlFor="boundary_wkt">{t('parcel.boundary')}</Label>
                <Textarea
                    id="boundary_wkt"
                    dir="ltr"
                    rows={4}
                    className="font-mono text-xs"
                    value={data.boundary_wkt}
                    onChange={(event) => setData('boundary_wkt', event.target.value)}
                    required
                />
                <FieldError message={errors.boundary_wkt} />
            </div>
            <div className="space-y-2 sm:col-span-2">
                <Label htmlFor="reason">{t('parcel.reason')}</Label>
                <Input
                    id="reason"
                    value={data.reason}
                    onChange={(event) => setData('reason', event.target.value)}
                    required
                />
                <FieldError message={errors.reason} />
            </div>
            <div className="sm:col-span-2">
                <Button type="submit" disabled={processing}>
                    {t('parcel.save')}
                </Button>
            </div>
        </form>
    );
}
