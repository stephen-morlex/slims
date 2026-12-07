import { router } from '@inertiajs/react';
import { useState, type FormEvent } from 'react';

import { PARTY_TYPES } from '@/components/parties/standing';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { useI18n } from '@/lib/i18n';

const ALL = 'all';

/** The register's search bar; loaded after the list has painted. */
export default function PartyFilters({ filters }: { filters: { q: string; party_type: string | null } }) {
    const { t } = useI18n();
    const [q, setQ] = useState(filters.q);
    const [partyType, setPartyType] = useState(filters.party_type ?? ALL);

    function search(event: FormEvent) {
        event.preventDefault();
        const query: Record<string, string> = {};
        if (q.trim()) {
            query.q = q.trim();
        }
        if (partyType !== ALL) {
            query.party_type = partyType;
        }
        router.get('/parties', query, { preserveState: true, replace: true });
    }

    return (
        <form onSubmit={search} className="flex flex-wrap gap-2">
            <Input
                type="search"
                value={q}
                onChange={(event) => setQ(event.target.value)}
                placeholder={t('party.search')}
                aria-label={t('party.search')}
                className="min-w-56 flex-1"
            />
            <Select value={partyType} onValueChange={(value) => value && setPartyType(value)}>
                <SelectTrigger className="w-48" aria-label={t('party.type')}>
                    <SelectValue />
                </SelectTrigger>
                <SelectContent>
                    <SelectItem value={ALL}>{t('party.all_types')}</SelectItem>
                    {PARTY_TYPES.map((type) => (
                        <SelectItem key={type} value={type}>
                            {t(`party.types.${type}`)}
                        </SelectItem>
                    ))}
                </SelectContent>
            </Select>
            <Button type="submit" variant="secondary">
                {t('party.search_button')}
            </Button>
        </form>
    );
}
