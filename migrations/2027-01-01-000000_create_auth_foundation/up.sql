CREATE TABLE auth_users (
    id UUID PRIMARY KEY,
    phone_number VARCHAR(16) NOT NULL,
    phone_verified_at TIMESTAMPTZ,
    first_name VARCHAR(80),
    last_name VARCHAR(80),
    email VARCHAR(254),
    status VARCHAR(16) NOT NULL DEFAULT 'active',
    created_at TIMESTAMPTZ NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL,
    CONSTRAINT uq_auth_users_phone UNIQUE (phone_number),
    CONSTRAINT ck_auth_users_phone_e164 CHECK (phone_number ~ '^\\+[1-9][0-9]{7,14}$'),
    CONSTRAINT ck_auth_users_first_name CHECK (first_name IS NULL OR (first_name = btrim(first_name) AND char_length(first_name) BETWEEN 1 AND 80)),
    CONSTRAINT ck_auth_users_last_name CHECK (last_name IS NULL OR (last_name = btrim(last_name) AND char_length(last_name) BETWEEN 1 AND 80)),
    CONSTRAINT ck_auth_users_email CHECK (email IS NULL OR (email = btrim(email) AND char_length(email) BETWEEN 3 AND 254)),
    CONSTRAINT ck_auth_users_status CHECK (status IN ('active', 'suspended', 'disabled')),
    CONSTRAINT ck_auth_users_timestamps CHECK (created_at <= updated_at)
);

CREATE TABLE auth_roles (
    id UUID PRIMARY KEY,
    code VARCHAR(48) NOT NULL UNIQUE,
    title VARCHAR(100) NOT NULL,
    is_system BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL,
    CONSTRAINT ck_auth_roles_code CHECK (code = lower(code) AND code ~ '^[a-z][a-z0-9_]{1,47}$')
);

CREATE TABLE auth_permissions (
    id UUID PRIMARY KEY,
    code VARCHAR(80) NOT NULL UNIQUE,
    description VARCHAR(240) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL,
    CONSTRAINT ck_auth_permissions_code CHECK (code = lower(code) AND code ~ '^[a-z][a-z0-9_.]{1,79}$')
);

CREATE TABLE auth_user_roles (
    user_id UUID NOT NULL REFERENCES auth_users(id) ON DELETE CASCADE,
    role_id UUID NOT NULL REFERENCES auth_roles(id) ON DELETE RESTRICT,
    assigned_at TIMESTAMPTZ NOT NULL,
    assigned_by UUID REFERENCES auth_users(id) ON DELETE SET NULL,
    PRIMARY KEY (user_id, role_id)
);
CREATE INDEX ix_auth_user_roles_role ON auth_user_roles (role_id, user_id);

CREATE TABLE auth_role_permissions (
    role_id UUID NOT NULL REFERENCES auth_roles(id) ON DELETE CASCADE,
    permission_id UUID NOT NULL REFERENCES auth_permissions(id) ON DELETE CASCADE,
    PRIMARY KEY (role_id, permission_id)
);
CREATE INDEX ix_auth_role_permissions_permission ON auth_role_permissions (permission_id, role_id);

CREATE TABLE auth_sessions (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES auth_users(id) ON DELETE CASCADE,
    audience VARCHAR(12) NOT NULL,
    token_hash BYTEA NOT NULL UNIQUE,
    device_name VARCHAR(120),
    user_agent VARCHAR(512),
    ip_address INET,
    created_at TIMESTAMPTZ NOT NULL,
    last_seen_at TIMESTAMPTZ NOT NULL,
    idle_expires_at TIMESTAMPTZ NOT NULL,
    absolute_expires_at TIMESTAMPTZ NOT NULL,
    revoked_at TIMESTAMPTZ,
    CONSTRAINT ck_auth_sessions_audience CHECK (audience IN ('customer', 'admin')),
    CONSTRAINT ck_auth_sessions_expiry CHECK (created_at <= last_seen_at AND last_seen_at <= absolute_expires_at AND idle_expires_at <= absolute_expires_at),
    CONSTRAINT ck_auth_sessions_device_name CHECK (device_name IS NULL OR char_length(device_name) BETWEEN 1 AND 120),
    CONSTRAINT ck_auth_sessions_user_agent CHECK (user_agent IS NULL OR char_length(user_agent) <= 512)
);
CREATE INDEX ix_auth_sessions_user_active ON auth_sessions (user_id, audience, last_seen_at DESC) WHERE revoked_at IS NULL;
CREATE INDEX ix_auth_sessions_expiry ON auth_sessions (idle_expires_at, absolute_expires_at) WHERE revoked_at IS NULL;

CREATE TABLE auth_otp_challenges (
    id UUID PRIMARY KEY,
    phone_number VARCHAR(16) NOT NULL,
    purpose VARCHAR(20) NOT NULL,
    code_hash BYTEA NOT NULL,
    created_at TIMESTAMPTZ NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL,
    resend_after TIMESTAMPTZ NOT NULL,
    attempt_count SMALLINT NOT NULL DEFAULT 0,
    consumed_at TIMESTAMPTZ,
    CONSTRAINT ck_auth_otp_phone CHECK (phone_number ~ '^\\+[1-9][0-9]{7,14}$'),
    CONSTRAINT ck_auth_otp_purpose CHECK (purpose IN ('customer_login', 'admin_login')),
    CONSTRAINT ck_auth_otp_attempts CHECK (attempt_count BETWEEN 0 AND 10),
    CONSTRAINT ck_auth_otp_times CHECK (created_at < expires_at AND created_at <= resend_after)
);
CREATE INDEX ix_auth_otp_phone_active ON auth_otp_challenges (phone_number, purpose, created_at DESC) WHERE consumed_at IS NULL;

INSERT INTO auth_roles (id, code, title, is_system, created_at) VALUES
    ('00000000-0000-4000-8000-000000000001', 'customer', 'Customer', TRUE, now()),
    ('00000000-0000-4000-8000-000000000002', 'support_operator', 'Support operator', TRUE, now()),
    ('00000000-0000-4000-8000-000000000003', 'catalog_manager', 'Catalog manager', TRUE, now()),
    ('00000000-0000-4000-8000-000000000004', 'order_manager', 'Order manager', TRUE, now()),
    ('00000000-0000-4000-8000-000000000005', 'admin', 'Administrator', TRUE, now()),
    ('00000000-0000-4000-8000-000000000006', 'super_admin', 'Super administrator', TRUE, now());

INSERT INTO auth_permissions (id, code, description, created_at) VALUES
    ('10000000-0000-4000-8000-000000000001', 'catalog.read', 'Read public catalog', now()),
    ('10000000-0000-4000-8000-000000000002', 'catalog.manage', 'Create and update catalog items', now()),
    ('10000000-0000-4000-8000-000000000003', 'categories.manage', 'Manage categories', now()),
    ('10000000-0000-4000-8000-000000000004', 'attributes.manage', 'Manage attributes', now()),
    ('10000000-0000-4000-8000-000000000005', 'product_types.manage', 'Manage product types', now()),
    ('10000000-0000-4000-8000-000000000006', 'inventory.read', 'Read inventory', now()),
    ('10000000-0000-4000-8000-000000000007', 'inventory.manage', 'Manage inventory', now()),
    ('10000000-0000-4000-8000-000000000008', 'orders.read', 'Read orders', now()),
    ('10000000-0000-4000-8000-000000000009', 'orders.manage', 'Manage orders', now()),
    ('10000000-0000-4000-8000-000000000010', 'customers.read', 'Read customer records for support', now()),
    ('10000000-0000-4000-8000-000000000011', 'access_control.manage', 'Manage roles and permissions', now()),
    ('10000000-0000-4000-8000-000000000012', 'delivery.manage', 'Manage delivery methods and coverage', now());

-- Customer permissions are intentionally limited to customer-owned resources,
-- which are additionally protected by owner checks in application use cases.
INSERT INTO auth_role_permissions (role_id, permission_id)
SELECT '00000000-0000-4000-8000-000000000001', id FROM auth_permissions WHERE code = 'catalog.read';

INSERT INTO auth_role_permissions (role_id, permission_id)
SELECT '00000000-0000-4000-8000-000000000002', id FROM auth_permissions
WHERE code IN ('orders.read', 'customers.read');

INSERT INTO auth_role_permissions (role_id, permission_id)
SELECT '00000000-0000-4000-8000-000000000003', id FROM auth_permissions
WHERE code IN ('catalog.read', 'catalog.manage', 'categories.manage', 'attributes.manage', 'product_types.manage');

INSERT INTO auth_role_permissions (role_id, permission_id)
SELECT '00000000-0000-4000-8000-000000000004', id FROM auth_permissions
WHERE code IN ('orders.read', 'orders.manage', 'inventory.read');

INSERT INTO auth_role_permissions (role_id, permission_id)
SELECT '00000000-0000-4000-8000-000000000005', id FROM auth_permissions
WHERE code <> 'access_control.manage';

INSERT INTO auth_role_permissions (role_id, permission_id)
SELECT '00000000-0000-4000-8000-000000000006', id FROM auth_permissions;
