-- Roles y permisos semilla (demo, configurables; NO es política real, Q06 pendiente).
INSERT INTO access_roles (code, name) VALUES
    ('planning',   'Planificación'),
    ('direction',  'Dirección'),
    ('supervisor', 'Supervisión'),
    ('agent',      'Agente'),
    ('admin',      'Administración');

INSERT INTO role_permissions (role_id, permission)
SELECT r.id, p.permission
FROM access_roles r
JOIN (VALUES
    ('planning',   'org.read'), ('planning', 'org.write'),
    ('planning',   'workforce.read'), ('planning', 'workforce.write'), ('planning', 'audit.read'),
    ('admin',      'org.read'), ('admin', 'org.write'), ('admin', 'audit.read'),
    ('direction',  'org.read'), ('direction', 'workforce.read'),
    ('supervisor', 'org.read'), ('supervisor', 'workforce.read')
) AS p (role_code, permission) ON p.role_code = r.code;
