import { Link, useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import { FieldError } from '@/components/field-error';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { useI18n } from '@/lib/i18n';

export type Certificate = {
    id: string;
    number: string;
    copy: number;
    kind: 'title' | 'customary';
    issued_at: string;
    reason: string | null;
};

/** A folio's printed certificates and, for registrars, the print form; loaded after first paint. */
export default function CertificatesPanel({
    folioId,
    certificates,
    canIssue,
}: {
    folioId: string;
    certificates: Certificate[];
    canIssue: boolean;
}) {
    const { t, locale } = useI18n();
    const { data, setData, post, processing, errors } = useForm({ reason: '' });

    function submit(event: FormEvent) {
        event.preventDefault();
        post(`/folios/${folioId}/certificates`, { preserveScroll: true });
    }

    return (
        <div className="space-y-6">
            {certificates.length === 0 ? (
                <p className="text-sm text-muted-foreground">{t('certificate.none')}</p>
            ) : (
                <Table>
                    <TableHeader>
                        <TableRow>
                            <TableHead>{t('certificate.number')}</TableHead>
                            <TableHead>{t('certificate.copy')}</TableHead>
                            <TableHead>{t('certificate.issued_at')}</TableHead>
                            <TableHead />
                        </TableRow>
                    </TableHeader>
                    <TableBody>
                        {certificates.map((certificate) => (
                            <TableRow key={certificate.id}>
                                <TableCell>
                                    <span dir="ltr" className="font-mono text-xs">
                                        {certificate.number}
                                    </span>
                                    <div className="text-xs text-muted-foreground">
                                        {t(`certificate.kinds.${certificate.kind}`)}
                                    </div>
                                </TableCell>
                                <TableCell className="tabular-nums">
                                    {certificate.copy.toLocaleString(locale.lang)}
                                    {certificate.copy > 1 && (
                                        <Badge variant="secondary" className="ms-2" title={certificate.reason ?? ''}>
                                            {t('certificate.duplicate')}
                                        </Badge>
                                    )}
                                </TableCell>
                                <TableCell>{new Date(certificate.issued_at).toLocaleString(locale.lang)}</TableCell>
                                <TableCell className="text-end">
                                    <Link
                                        href={`/certificates/${certificate.id}`}
                                        className="text-primary hover:underline"
                                    >
                                        {t('certificate.open')}
                                    </Link>
                                </TableCell>
                            </TableRow>
                        ))}
                    </TableBody>
                </Table>
            )}

            {canIssue && (
                <form onSubmit={submit} className="space-y-3">
                    <div className="space-y-2">
                        <Label htmlFor="reason">{t('certificate.reason')}</Label>
                        <Input
                            id="reason"
                            value={data.reason}
                            maxLength={500}
                            onChange={(event) => setData('reason', event.target.value)}
                        />
                        <p className="text-xs text-muted-foreground">{t('certificate.reason_hint')}</p>
                        <FieldError message={errors.reason} />
                    </div>
                    <Button type="submit" disabled={processing}>
                        {t('certificate.print')}
                    </Button>
                </form>
            )}
        </div>
    );
}
