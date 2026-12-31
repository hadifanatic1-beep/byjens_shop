// @generated automatically by Diesel CLI.

diesel::table! {
    auth_users (id) {
        id -> Uuid,
        #[max_length = 16]
        phone_number -> Varchar,
        phone_verified_at -> Nullable<Timestamptz>,
        #[max_length = 80]
        first_name -> Nullable<Varchar>,
        #[max_length = 80]
        last_name -> Nullable<Varchar>,
        #[max_length = 254]
        email -> Nullable<Varchar>,
        #[max_length = 16]
        status -> Varchar,
        created_at -> Timestamptz,
        updated_at -> Timestamptz,
    }
}

diesel::table! {
    auth_roles (id) {
        id -> Uuid,
        #[max_length = 48]
        code -> Varchar,
        #[max_length = 100]
        title -> Varchar,
        is_system -> Bool,
        created_at -> Timestamptz,
    }
}

diesel::table! {
    auth_permissions (id) {
        id -> Uuid,
        #[max_length = 80]
        code -> Varchar,
        #[max_length = 240]
        description -> Varchar,
        created_at -> Timestamptz,
    }
}

diesel::table! {
    auth_user_roles (user_id, role_id) {
        user_id -> Uuid,
        role_id -> Uuid,
        assigned_at -> Timestamptz,
        assigned_by -> Nullable<Uuid>,
    }
}

diesel::table! {
    auth_role_permissions (role_id, permission_id) {
        role_id -> Uuid,
        permission_id -> Uuid,
    }
}

diesel::table! {
    auth_sessions (id) {
        id -> Uuid,
        user_id -> Uuid,
        #[max_length = 12]
        audience -> Varchar,
        token_hash -> Binary,
        #[max_length = 120]
        device_name -> Nullable<Varchar>,
        #[max_length = 512]
        user_agent -> Nullable<Varchar>,
        ip_address -> Nullable<Inet>,
        created_at -> Timestamptz,
        last_seen_at -> Timestamptz,
        idle_expires_at -> Timestamptz,
        absolute_expires_at -> Timestamptz,
        revoked_at -> Nullable<Timestamptz>,
    }
}

diesel::table! {
    auth_otp_challenges (id) {
        id -> Uuid,
        #[max_length = 16]
        phone_number -> Varchar,
        #[max_length = 20]
        purpose -> Varchar,
        code_hash -> Binary,
        created_at -> Timestamptz,
        expires_at -> Timestamptz,
        resend_after -> Timestamptz,
        attempt_count -> Int2,
        consumed_at -> Nullable<Timestamptz>,
    }
}

diesel::table! {
    delivery_methods (id) {
        id -> Uuid,
        #[max_length = 32]
        code -> Varchar,
        #[max_length = 120]
        title -> Varchar,
        fee_minor -> Int8,
        #[max_length = 3]
        currency -> Varchar,
        min_delivery_days -> Int4,
        max_delivery_days -> Int4,
        is_active -> Bool,
        created_at -> Timestamptz,
        updated_at -> Timestamptz,
    }
}

diesel::table! {
    delivery_coverage_rules (id) {
        id -> Uuid,
        delivery_method_id -> Uuid,
        #[max_length = 2]
        country_code -> Varchar,
        #[max_length = 160]
        region -> Nullable<Varchar>,
        #[max_length = 160]
        city -> Nullable<Varchar>,
        #[max_length = 32]
        postal_code_prefix -> Nullable<Varchar>,
        priority -> Int4,
        is_active -> Bool,
        created_at -> Timestamptz,
        updated_at -> Timestamptz,
    }
}

diesel::table! {
    delivery_addresses (id) {
        id -> Uuid,
        owner_user_id -> Uuid,
        #[max_length = 80]
        label -> Nullable<Varchar>,
        #[max_length = 160]
        recipient_name -> Varchar,
        #[max_length = 32]
        recipient_phone -> Varchar,
        #[max_length = 2]
        country_code -> Varchar,
        #[max_length = 160]
        region -> Nullable<Varchar>,
        #[max_length = 160]
        city -> Varchar,
        #[max_length = 32]
        postal_code -> Nullable<Varchar>,
        #[max_length = 240]
        address_line_1 -> Varchar,
        #[max_length = 240]
        address_line_2 -> Nullable<Varchar>,
        latitude_e7 -> Nullable<Int4>,
        longitude_e7 -> Nullable<Int4>,
        is_default -> Bool,
        created_at -> Timestamptz,
        updated_at -> Timestamptz,
    }
}

diesel::table! {
    orders (id) {
        id -> Uuid,
        #[max_length = 32]
        number -> Varchar,
        buyer_user_id -> Uuid,
        #[max_length = 24]
        status -> Varchar,
        #[max_length = 80]
        buyer_first_name -> Varchar,
        #[max_length = 80]
        buyer_last_name -> Varchar,
        #[max_length = 32]
        buyer_phone -> Varchar,
        #[max_length = 254]
        buyer_email -> Nullable<Varchar>,
        #[max_length = 160]
        recipient_name -> Varchar,
        #[max_length = 32]
        recipient_phone -> Varchar,
        #[max_length = 160]
        shipping_country -> Varchar,
        #[max_length = 160]
        shipping_region -> Nullable<Varchar>,
        #[max_length = 160]
        shipping_city -> Varchar,
        #[max_length = 32]
        shipping_postal_code -> Nullable<Varchar>,
        #[max_length = 240]
        shipping_address_line_1 -> Varchar,
        #[max_length = 240]
        shipping_address_line_2 -> Nullable<Varchar>,
        shipping_latitude_e7 -> Nullable<Int4>,
        shipping_longitude_e7 -> Nullable<Int4>,
        #[max_length = 3]
        currency -> Varchar,
        subtotal_minor -> Int8,
        total_minor -> Int8,
        total_quantity -> Int8,
        reservation_expires_at -> Nullable<Timestamptz>,
        created_at -> Timestamptz,
        updated_at -> Timestamptz,
    }
}

diesel::table! {
    order_items (id) {
        id -> Uuid,
        order_id -> Uuid,
        product_id -> Uuid,
        variant_id -> Nullable<Uuid>,
        #[max_length = 100]
        sku_snapshot -> Nullable<Varchar>,
        #[max_length = 240]
        title_snapshot -> Varchar,
        quantity -> Int8,
        fulfilled_quantity -> Int8,
        unit_price_minor -> Int8,
        line_total_minor -> Int8,
    }
}

diesel::table! {
    order_reservation_attempts (order_id) {
        order_id -> Uuid,
        #[max_length = 32]
        warehouse_code -> Varchar,
        #[max_length = 20]
        status -> Varchar,
        reservation_expires_at -> Timestamptz,
        next_attempt_at -> Timestamptz,
        attempt_count -> Int4,
        claimed_until -> Nullable<Timestamptz>,
        claim_token -> Nullable<Uuid>,
        last_error -> Nullable<Text>,
        created_at -> Timestamptz,
        updated_at -> Timestamptz,
    }
}

diesel::table! {
    order_item_reservations (order_item_id) {
        order_item_id -> Uuid,
        order_id -> Uuid,
        inventory_item_id -> Nullable<Uuid>,
        reservation_id -> Nullable<Uuid>,
        idempotency_key -> Uuid,
        release_idempotency_key -> Uuid,
        quantity -> Int8,
        #[max_length = 20]
        status -> Varchar,
        last_error -> Nullable<Text>,
        created_at -> Timestamptz,
        updated_at -> Timestamptz,
    }
}

diesel::table! {
    attribute_options (id) {
        id -> Uuid,
        attribute_id -> Uuid,
        #[max_length = 100]
        code -> Varchar,
        #[max_length = 100]
        title_fa -> Varchar,
        #[max_length = 100]
        title_en -> Varchar,
        sort_order -> Int4,
        is_active -> Bool,
    }
}

diesel::table! {
    attributes (id) {
        id -> Uuid,
        #[max_length = 100]
        code -> Varchar,
        #[max_length = 100]
        title_fa -> Varchar,
        #[max_length = 100]
        title_en -> Varchar,
        description -> Nullable<Text>,
        #[max_length = 20]
        data_type -> Varchar,
        #[max_length = 16]
        unit -> Nullable<Varchar>,
        #[max_length = 20]
        status -> Varchar,
        created_at -> Timestamptz,
        updated_at -> Timestamptz,
    }
}

diesel::table! {
    categories (id) {
        id -> Uuid,
        #[max_length = 120]
        slug -> Varchar,
        description -> Nullable<Text>,
        parent_id -> Nullable<Uuid>,
        created_at -> Timestamptz,
        updated_at -> Timestamptz,
        title_fa -> Text,
        title_en -> Text,
        sort -> Int4,
        product_type_id -> Nullable<Uuid>,
    }
}

diesel::table! {
    category_attribute_filters (category_id, attribute_id) {
        category_id -> Uuid,
        attribute_id -> Uuid,
        sort_order -> Int4,
    }
}

diesel::table! {
    product_attribute_values (product_id, attribute_id) {
        product_id -> Uuid,
        attribute_id -> Uuid,
        option_id -> Nullable<Uuid>,
        value -> Nullable<Text>,
    }
}

diesel::table! {
    product_categories (product_id, category_id) {
        product_id -> Uuid,
        category_id -> Uuid,
        created_at -> Timestamptz,
    }
}

diesel::table! {
    product_images (id) {
        id -> Uuid,
        product_id -> Uuid,
        url -> Text,
        alt_text -> Nullable<Text>,
        sort_order -> Int4,
    }
}

diesel::table! {
    product_type_attributes (product_type_id, attribute_id) {
        product_type_id -> Uuid,
        attribute_id -> Uuid,
        created_at -> Timestamptz,
        is_required -> Bool,
        is_variant_axis -> Bool,
    }
}

diesel::table! {
    product_types (id) {
        id -> Uuid,
        #[max_length = 100]
        code -> Varchar,
        #[max_length = 100]
        title_fa -> Varchar,
        #[max_length = 100]
        title_en -> Varchar,
        description -> Nullable<Text>,
        #[max_length = 20]
        status -> Varchar,
        current_axis_config_version_id -> Nullable<Uuid>,
        created_at -> Timestamptz,
        updated_at -> Timestamptz,
    }
}

diesel::table! {
    product_type_axis_config_versions (id) {
        id -> Uuid,
        product_type_id -> Uuid,
        version_no -> Int4,
        #[max_length = 20]
        status -> Varchar,
        created_at -> Timestamptz,
        sealed_at -> Nullable<Timestamptz>,
    }
}

diesel::table! {
    product_type_axis_config_version_axes (axis_config_version_id, attribute_id) {
        product_type_id -> Uuid,
        axis_config_version_id -> Uuid,
        attribute_id -> Uuid,
        sort_order -> Int4,
    }
}

diesel::table! {
    inventory_items (id) {
        id -> Uuid,
        sellable_item_id -> Uuid,
        created_at -> Timestamptz,
        #[max_length = 16]
        status -> Varchar,
        lifecycle_revision -> Int2,
    }
}

diesel::table! {
    inventory_lifecycle_inbox (event_id) {
        event_id -> Uuid,
        subject_id -> Uuid,
        subject_revision -> Int2,
        #[max_length = 64]
        event_type -> Varchar,
        received_at -> Timestamptz,
    }
}

diesel::table! {
    product_sellable_item_outbox (id) {
        id -> Uuid,
        subject_id -> Uuid,
        subject_revision -> Int2,
        #[max_length = 64]
        event_type -> Varchar,
        schema_version -> Int2,
        payload -> Jsonb,
        occurred_at -> Timestamptz,
        available_at -> Timestamptz,
        attempts -> Int4,
        claimed_until -> Nullable<Timestamptz>,
        claim_token -> Nullable<Uuid>,
        delivered_at -> Nullable<Timestamptz>,
        dead_lettered_at -> Nullable<Timestamptz>,
        last_error -> Nullable<Text>,
    }
}

diesel::table! {
    inventory_stock_movements (id) {
        id -> Uuid,
        inventory_item_id -> Uuid,
        warehouse_id -> Uuid,
        sequence -> Int8,
        #[max_length = 24]
        movement_type -> Varchar,
        quantity_delta -> Int8,
        quantity_before -> Int8,
        quantity_after -> Int8,
        #[max_length = 32]
        reason_code -> Nullable<Varchar>,
        idempotency_key -> Uuid,
        #[max_length = 48]
        source_type -> Nullable<Varchar>,
        source_id -> Nullable<Uuid>,
        recorded_at -> Timestamptz,
    }
}

diesel::table! {
    inventory_stock_reservations (id) {
        id -> Uuid,
        inventory_item_id -> Uuid,
        warehouse_id -> Uuid,
        #[max_length = 48]
        reference_type -> Varchar,
        reference_id -> Uuid,
        idempotency_key -> Uuid,
        quantity -> Int8,
        fulfilled_quantity -> Int8,
        released_quantity -> Int8,
        expired_quantity -> Int8,
        #[max_length = 16]
        status -> Varchar,
        expires_at -> Nullable<Timestamptz>,
        created_at -> Timestamptz,
        updated_at -> Timestamptz,
    }
}

diesel::table! {
    inventory_stock_reservation_events (id) {
        id -> Uuid,
        reservation_id -> Uuid,
        sequence -> Int8,
        #[max_length = 24]
        event_type -> Varchar,
        quantity -> Int8,
        remaining_quantity -> Int8,
        idempotency_key -> Uuid,
        occurred_at -> Timestamptz,
    }
}

diesel::table! {
    inventory_stock_levels (inventory_item_id, warehouse_id) {
        inventory_item_id -> Uuid,
        warehouse_id -> Uuid,
        on_hand_quantity -> Int8,
        reserved_quantity -> Int8,
        last_movement_sequence -> Int8,
        updated_at -> Timestamptz,
    }
}

diesel::table! {
    warehouses (id) {
        id -> Uuid,
        #[max_length = 32]
        code -> Varchar,
        #[max_length = 120]
        name -> Varchar,
        #[max_length = 16]
        status -> Varchar,
        created_at -> Timestamptz,
        updated_at -> Timestamptz,
    }
}

diesel::table! {
    product_variants (id) {
        id -> Uuid,
        product_id -> Uuid,
        #[max_length = 64]
        sku -> Nullable<Varchar>,
        combination_key -> Text,
        price_minor -> Int8,
        stock_quantity -> Int8,
        created_at -> Timestamptz,
        updated_at -> Timestamptz,
    }
}

diesel::table! {
    products (id) {
        id -> Uuid,
        #[max_length = 100]
        title_fa -> Varchar,
        #[max_length = 100]
        title_en -> Varchar,
        #[max_length = 120]
        slug -> Varchar,
        description -> Nullable<Text>,
        created_at -> Timestamptz,
        updated_at -> Timestamptz,
        price_minor -> Int8,
        #[max_length = 3]
        currency -> Varchar,
        stock_quantity -> Int8,
        product_type_id -> Uuid,
        axis_config_version_id -> Uuid,
    }
}

diesel::table! {
    sellable_items (id) {
        id -> Uuid,
        product_id -> Nullable<Uuid>,
        product_variant_id -> Nullable<Uuid>,
        created_at -> Timestamptz,
    }
}

diesel::table! {
    variant_attribute_options (variant_id, attribute_id) {
        variant_id -> Uuid,
        attribute_id -> Uuid,
        option_id -> Uuid,
    }
}

diesel::joinable!(auth_sessions -> auth_users (user_id));
diesel::joinable!(auth_user_roles -> auth_users (user_id));
diesel::joinable!(auth_user_roles -> auth_roles (role_id));
diesel::joinable!(auth_role_permissions -> auth_roles (role_id));
diesel::joinable!(auth_role_permissions -> auth_permissions (permission_id));
diesel::joinable!(delivery_coverage_rules -> delivery_methods (delivery_method_id));
diesel::joinable!(order_items -> orders (order_id));
diesel::joinable!(order_reservation_attempts -> orders (order_id));
diesel::joinable!(order_item_reservations -> orders (order_id));
diesel::joinable!(order_item_reservations -> order_items (order_item_id));
diesel::joinable!(attribute_options -> attributes (attribute_id));
diesel::joinable!(categories -> product_types (product_type_id));
diesel::joinable!(category_attribute_filters -> attributes (attribute_id));
diesel::joinable!(category_attribute_filters -> categories (category_id));
diesel::joinable!(product_attribute_values -> attributes (attribute_id));
diesel::joinable!(product_attribute_values -> products (product_id));
diesel::joinable!(product_categories -> categories (category_id));
diesel::joinable!(product_categories -> products (product_id));
diesel::joinable!(product_images -> products (product_id));
diesel::joinable!(product_type_attributes -> attributes (attribute_id));
diesel::joinable!(product_type_attributes -> product_types (product_type_id));
diesel::joinable!(product_type_axis_config_version_axes -> attributes (attribute_id));
diesel::joinable!(product_type_axis_config_version_axes -> product_type_axis_config_versions (axis_config_version_id));
diesel::joinable!(product_type_axis_config_versions -> product_types (product_type_id));
diesel::joinable!(inventory_stock_reservation_events -> inventory_stock_reservations (reservation_id));
diesel::joinable!(inventory_stock_levels -> inventory_items (inventory_item_id));
diesel::joinable!(inventory_stock_levels -> warehouses (warehouse_id));
diesel::joinable!(product_variants -> products (product_id));
diesel::joinable!(products -> product_types (product_type_id));
diesel::joinable!(sellable_items -> product_variants (product_variant_id));
diesel::joinable!(sellable_items -> products (product_id));
diesel::joinable!(variant_attribute_options -> product_variants (variant_id));

diesel::allow_tables_to_appear_in_same_query!(
    auth_users,
    auth_roles,
    auth_permissions,
    auth_user_roles,
    auth_role_permissions,
    auth_sessions,
    auth_otp_challenges,
    delivery_methods,
    delivery_coverage_rules,
    delivery_addresses,
    attribute_options,
    order_items,
    order_reservation_attempts,
    order_item_reservations,
    orders,
    attributes,
    categories,
    category_attribute_filters,
    product_attribute_values,
    product_categories,
    product_images,
    product_type_attributes,
    inventory_items,
    inventory_stock_levels,
    inventory_stock_movements,
    inventory_stock_reservations,
    inventory_stock_reservation_events,
    inventory_lifecycle_inbox,
    product_sellable_item_outbox,
    warehouses,
    product_type_axis_config_version_axes,
    product_type_axis_config_versions,
    product_types,
    product_variants,
    products,
    sellable_items,
    variant_attribute_options,
);
