-- Permisos de demo de planificación (configurables; NO es política real, Q06 pendiente).
INSERT INTO role_permissions (role_id, permission)
SELECT r.id, p.permission
FROM access_roles r
JOIN (VALUES
    ('planning',   'schedule.read'), ('planning', 'schedule.write'), ('planning', 'catalog.write'),
    ('direction',  'schedule.read'),
    ('supervisor', 'schedule.read'),
    ('admin',      'catalog.write')
) AS p (role_code, permission) ON p.role_code = r.code;
