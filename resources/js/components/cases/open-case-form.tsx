import { useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import type { CaseType } from '@/components/cases/types';
import { FieldError } from '@/components/field-error';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Textarea } from '@/components/ui/textarea';
import { useI18n } from '@/lib/i18n';

type Unit = { path: string; name: string };

/** Opening a case; loaded after the case list has painted. */
export default function OpenCase({ caseTypes, units }: { caseTypes: CaseType[]; units: Unit[] }) {
    const { t } = useI18n();
    const { data, setData, post, processing, errors } = useForm({
        case_type: caseTypes[0]?.code ?? '',
        jurisdiction_path: units[0]?.path ?? '',
        parcel_id: '',
        applicant_ref: '',
        summary: '',
    });

    function submit(event: FormEvent) {
        event.preventDefault();
        post('/cases');
    }

    return (
        <Card>
            <CardHeader>
                <CardTitle>{t('cases.open_case')}</CardTitle>
            </CardHeader>
            <CardContent>
                <form onSubmit={submit} className="grid gap-4 sm:grid-cols-2">
                    <div className="space-y-2">
                        <Label htmlFor="case_type">{t('cases.type')}</Label>
                        <Select value={data.case_type} onValueChange={(value) => value && setData('case_type', value)}>
                            <SelectTrigger id="case_type" className="w-full">
                                <SelectValue />
                            </SelectTrigger>
                            <SelectContent>
                                {caseTypes.map((type) => (
                                    <SelectItem key={type.code} value={type.code}>
                                        {t(`cases.types.${type.code}`)}
                                    </SelectItem>
                                ))}
                            </SelectContent>
                        </Select>
                        <FieldError message={errors.case_type} />
                    </div>
                    <div className="space-y-2">
                        <Label htmlFor="jurisdiction_path">{t('cases.jurisdiction')}</Label>
                        <Select
                            value={data.jurisdiction_path}
                            onValueChange={(value) => value && setData('jurisdiction_path', value)}
                        >
                            <SelectTrigger id="jurisdiction_path" className="w-full">
                                <SelectValue />
                            </SelectTrigger>
                            <SelectContent>
                                {units.map((unit) => (
                                    <SelectItem key={unit.path} value={unit.path}>
                                        {unit.name} ({unit.path})
                                    </SelectItem>
                                ))}
                            </SelectContent>
                        </Select>
                        <FieldError message={errors.jurisdiction_path} />
                    </div>
                    <div className="space-y-2">
                        <Label htmlFor="parcel_id">{t('cases.parcel')}</Label>
                        <Input
                            id="parcel_id"
                            dir="ltr"
                            className="font-mono text-xs"
                            value={data.parcel_id}
                            onChange={(event) => setData('parcel_id', event.target.value)}
                        />
                        <FieldError message={errors.parcel_id} />
                    </div>
                    <div className="space-y-2">
                        <Label htmlFor="applicant_ref">{t('cases.applicant')}</Label>
                        <Input
                            id="applicant_ref"
                            value={data.applicant_ref}
                            onChange={(event) => setData('applicant_ref', event.target.value)}
                        />
                        <FieldError message={errors.applicant_ref} />
                    </div>
                    <div className="space-y-2 sm:col-span-2">
                        <Label htmlFor="summary">{t('cases.summary')}</Label>
                        <Textarea
                            id="summary"
                            rows={3}
                            value={data.summary}
                            onChange={(event) => setData('summary', event.target.value)}
                            required
                        />
                        <FieldError message={errors.summary} />
                    </div>
                    <div className="sm:col-span-2">
                        <Button type="submit" disabled={processing}>
                            {t('cases.open')}
                        </Button>
                    </div>
                </form>
            </CardContent>
        </Card>
    );
}
