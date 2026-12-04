import AppLayout from '../components/AppLayout';

interface Role {
    id: number;
    role_code: string;
    role_name: string;
    jurisdiction_path: string | null;
}

export default function Dashboard({ user, roles }: { user: { name: string }; roles: Role[] }) {
    return (
        <AppLayout title={`Welcome, ${user.name}`}>
            <h2 className="mb-2 text-sm font-medium text-zinc-500">Your roles</h2>
            {roles.length === 0 ? (
                <p className="text-sm">You have no roles yet. Ask an administrator to assign one.</p>
            ) : (
                <ul className="space-y-1 text-sm">
                    {roles.map((role) => (
                        <li key={role.id}>
                            {role.role_name} ({role.role_code}), {role.jurisdiction_path ?? 'national'}
                        </li>
                    ))}
                </ul>
            )}
        </AppLayout>
    );
}
