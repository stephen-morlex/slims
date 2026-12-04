import AppLayout from '../../components/AppLayout';

interface Entry {
    sequence: number;
    action: string;
    user_name: string | null;
    device_id: string | null;
    office_id: string;
    ip_address: string | null;
    reason: string | null;
    occurred_at: string;
    after: unknown;
}

export default function Trail({
    entityType,
    entityId,
    entries,
}: {
    entityType: string;
    entityId: string;
    entries: Entry[];
}) {
    return (
        <AppLayout title={`History of ${entityType} ${entityId}`}>
            {entries.length === 0 ? (
                <p className="text-sm">No audit events for this record.</p>
            ) : (
                <table className="w-full text-left text-sm">
                    <thead className="text-zinc-500">
                        <tr>
                            <th className="py-2">When (UTC)</th>
                            <th>What</th>
                            <th>Who</th>
                            <th>Device and office</th>
                            <th>Why</th>
                        </tr>
                    </thead>
                    <tbody>
                        {entries.map((entry) => (
                            <tr key={entry.sequence} className="border-t border-zinc-200 align-top">
                                <td className="py-2">{entry.occurred_at}</td>
                                <td>{entry.action}</td>
                                <td>{entry.user_name ?? 'system'}</td>
                                <td>
                                    {entry.device_id ?? 'server'}, {entry.office_id}
                                    {entry.ip_address && <div className="text-zinc-500">{entry.ip_address}</div>}
                                </td>
                                <td>{entry.reason}</td>
                            </tr>
                        ))}
                    </tbody>
                </table>
            )}
        </AppLayout>
    );
}
