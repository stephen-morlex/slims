import { Link } from '@inertiajs/react';
import type { ReactNode } from 'react';

export default function AppLayout({ title, children }: { title: string; children: ReactNode }) {
    return (
        <div className="min-h-screen bg-zinc-50 text-zinc-900">
            <header className="border-b border-zinc-200 bg-white">
                <nav className="mx-auto flex max-w-5xl items-center gap-6 px-4 py-3 text-sm">
                    <Link href="/dashboard" className="font-semibold">
                        SLIMS
                    </Link>
                    <Link href="/parcel-locks">Parcel locks</Link>
                    <Link href="/documents/new">Add evidence</Link>
                    <Link href="/rule-sets">Rule sets</Link>
                    <Link href="/users">Users</Link>
                    <Link href="/devices">Devices</Link>
                    <Link href="/logout" method="post" as="button" className="ml-auto text-zinc-500">
                        Sign out
                    </Link>
                </nav>
            </header>
            <main className="mx-auto max-w-5xl px-4 py-6">
                <h1 className="mb-4 text-xl font-semibold">{title}</h1>
                {children}
            </main>
        </div>
    );
}

export function FieldError({ message }: { message?: string }) {
    return message ? <p className="mt-1 text-sm text-red-700">{message}</p> : null;
}
