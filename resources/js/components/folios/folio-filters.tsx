import { router } from '@inertiajs/react';
import { useState, type FormEvent } from 'react';

import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { useI18n } from '@/lib/i18n';

/** The folio register's search bar; loaded after the list has painted. */
export default function FolioFilters({ filters }: { filters: { q: string } }) {
    const { t } = useI18n();
    const [q, setQ] = useState(filters.q);

    function search(event: FormEvent) {
        event.preventDefault();
        router.get('/folios', q.trim() ? { q: q.trim() } : {}, { preserveState: true, replace: true });
    }

    return (
        <form onSubmit={search} className="flex flex-wrap gap-2">
            <Input
                type="search"
                value={q}
                onChange={(event) => setQ(event.target.value)}
                placeholder={t('folio.search')}
                aria-label={t('folio.search')}
                className="min-w-56 flex-1"
            />
            <Button type="submit" variant="secondary">
                {t('folio.search_button')}
            </Button>
        </form>
    );
}
