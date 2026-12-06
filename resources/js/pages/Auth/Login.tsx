import { useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import { FieldError } from '@/components/field-error';
import { LanguageSwitcher } from '@/components/language-switcher';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { useI18n } from '@/lib/i18n';

export function AuthShell({ children }: { children: React.ReactNode }) {
    return (
        <main className="flex min-h-screen flex-col items-center justify-center gap-2 bg-muted/40 px-4">
            <div className="flex w-full max-w-sm justify-end">
                <LanguageSwitcher />
            </div>
            {children}
        </main>
    );
}

export default function Login({ smsCode }: { smsCode: boolean }) {
    const { t } = useI18n();
    const { data, setData, post, processing, errors } = useForm({ email: '', password: '' });

    function submit(event: FormEvent) {
        event.preventDefault();
        post('/login');
    }

    return (
        <AuthShell>
            <Card className="w-full max-w-sm">
                <CardHeader>
                    <CardTitle>{t('login.title')}</CardTitle>
                    <CardDescription>
                        {t(smsCode ? 'login.description' : 'login.description_password_only')}
                    </CardDescription>
                </CardHeader>
                <CardContent>
                    <form onSubmit={submit} className="space-y-4">
                        <div className="space-y-2">
                            <Label htmlFor="email">{t('login.email')}</Label>
                            <Input
                                id="email"
                                type="email"
                                dir="ltr"
                                value={data.email}
                                onChange={(event) => setData('email', event.target.value)}
                                autoComplete="username"
                                aria-invalid={Boolean(errors.email)}
                                required
                            />
                            <FieldError message={errors.email} />
                        </div>
                        <div className="space-y-2">
                            <Label htmlFor="password">{t('login.password')}</Label>
                            <Input
                                id="password"
                                type="password"
                                value={data.password}
                                onChange={(event) => setData('password', event.target.value)}
                                autoComplete="current-password"
                                aria-invalid={Boolean(errors.password)}
                                required
                            />
                            <FieldError message={errors.password} />
                        </div>
                        <Button type="submit" disabled={processing} className="w-full">
                            {t('login.continue')}
                        </Button>
                    </form>
                </CardContent>
            </Card>
        </AuthShell>
    );
}
