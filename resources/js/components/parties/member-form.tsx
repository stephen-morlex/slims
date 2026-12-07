import { useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import { FieldError } from '@/components/field-error';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { useI18n } from '@/lib/i18n';

const ROLES = ['trustee', 'member', 'heir'];

/** Names a trustee, member or heir of a group; loaded only for officers who record evidence. */
export default function MemberForm({ partyId }: { partyId: string }) {
    const { t } = useI18n();
    const { data, setData, post, processing, errors, reset, transform } = useForm({
        member: '',
        role: 'trustee',
        share: '',
    });

    function submit(event: FormEvent) {
        event.preventDefault();
        transform((values) => {
            const fields: Record<string, string> = { member: values.member, role: values.role };
            if (values.share.trim()) {
                fields.share = values.share;
            }
            return fields;
        });
        post(`/parties/${partyId}/members`, { preserveScroll: true, onSuccess: () => reset() });
    }

    return (
        <form onSubmit={submit} className="grid gap-4 sm:grid-cols-4">
            <div className="space-y-2 sm:col-span-2">
                <Label htmlFor="member">{t('party.member')}</Label>
                <Input
                    id="member"
                    dir="ltr"
                    value={data.member}
                    onChange={(event) => setData('member', event.target.value)}
                    required
                />
                <FieldError message={errors.member} />
            </div>
            <div className="space-y-2">
                <Label htmlFor="role">{t('party.role')}</Label>
                <Select value={data.role} onValueChange={(value) => value && setData('role', value)}>
                    <SelectTrigger id="role" className="w-full">
                        <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                        {ROLES.map((role) => (
                            <SelectItem key={role} value={role}>
                                {t(`party.roles.${role}`)}
                            </SelectItem>
                        ))}
                    </SelectContent>
                </Select>
                <FieldError message={errors.role} />
            </div>
            <div className="space-y-2">
                <Label htmlFor="share">{t('party.share')}</Label>
                <Input
                    id="share"
                    type="number"
                    min={0}
                    max={1}
                    step="0.01"
                    dir="ltr"
                    placeholder={t('party.share_hint')}
                    value={data.share}
                    onChange={(event) => setData('share', event.target.value)}
                />
                <FieldError message={errors.share} />
            </div>
            <div className="sm:col-span-4">
                <Button type="submit" disabled={processing}>
                    {t('party.add_member')}
                </Button>
            </div>
        </form>
    );
}
