-- Permisos de demo de publicación (configurables; NO es política real, Q06 pendiente).
INSERT INTO role_permissions (role_id, permission)
SELECT r.id, p.permission
FROM access_roles r
JOIN (VALUES
    ('planning',   'schedule.publish'), ('planning', 'schedule.read_own'),
    ('agent',      'schedule.read_own'),
    ('supervisor', 'schedule.read_own')
) AS p (role_code, permission) ON p.role_code = r.code;
