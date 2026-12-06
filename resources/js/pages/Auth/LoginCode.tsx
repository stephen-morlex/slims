import { useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import { FieldError } from '@/components/field-error';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { useI18n } from '@/lib/i18n';

import { AuthShell } from './Login';

export default function LoginCode() {
    const { t } = useI18n();
    const { data, setData, post, processing, errors } = useForm({ code: '' });

    function submit(event: FormEvent) {
        event.preventDefault();
        post('/login/code');
    }

    return (
        <AuthShell>
            <Card className="w-full max-w-sm">
                <CardHeader>
                    <CardTitle>{t('code.title')}</CardTitle>
                    <CardDescription>{t('code.description')}</CardDescription>
                </CardHeader>
                <CardContent>
                    <form onSubmit={submit} className="space-y-4">
                        <div className="space-y-2">
                            <Label htmlFor="code">{t('code.code')}</Label>
                            <Input
                                id="code"
                                dir="ltr"
                                inputMode="numeric"
                                autoComplete="one-time-code"
                                maxLength={6}
                                value={data.code}
                                onChange={(event) => setData('code', event.target.value)}
                                className="text-center text-lg tracking-widest"
                                aria-invalid={Boolean(errors.code)}
                                required
                            />
                            <FieldError message={errors.code} />
                        </div>
                        <Button type="submit" disabled={processing} className="w-full">
                            {t('code.sign_in')}
                        </Button>
                    </form>
                </CardContent>
            </Card>
        </AuthShell>
    );
}
