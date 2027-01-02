-- Lookups by courier order, refund and refund state no longer read whole tables.
SET @shipment_lookup_exists = (
    SELECT COUNT(*) FROM information_schema.STATISTICS
    WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = 'Shipments' AND INDEX_NAME = 'idx_shipments_shiprocket_order'
);
SET @shipment_lookup_sql = IF(@shipment_lookup_exists = 0,
    'ALTER TABLE Shipments ADD INDEX idx_shipments_shiprocket_order (shiprocket_order_id)',
    'SELECT 1');
PREPARE shipment_lookup_statement FROM @shipment_lookup_sql;
EXECUTE shipment_lookup_statement;
DEALLOCATE PREPARE shipment_lookup_statement;

SET @refund_gateway_exists = (
    SELECT COUNT(*) FROM information_schema.STATISTICS
    WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = 'RefundAttempts' AND INDEX_NAME = 'idx_refund_attempts_gateway'
);
SET @refund_gateway_sql = IF(@refund_gateway_exists = 0,
    'ALTER TABLE RefundAttempts ADD INDEX idx_refund_attempts_gateway (gateway_refund_id)',
    'SELECT 1');
PREPARE refund_gateway_statement FROM @refund_gateway_sql;
EXECUTE refund_gateway_statement;
DEALLOCATE PREPARE refund_gateway_statement;

SET @refund_status_exists = (
    SELECT COUNT(*) FROM information_schema.STATISTICS
    WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = 'RefundAttempts' AND INDEX_NAME = 'idx_refund_attempts_status'
);
SET @refund_status_sql = IF(@refund_status_exists = 0,
    'ALTER TABLE RefundAttempts ADD INDEX idx_refund_attempts_status (status, updated_at)',
    'SELECT 1');
PREPARE refund_status_statement FROM @refund_status_sql;
EXECUTE refund_status_statement;
DEALLOCATE PREPARE refund_status_statement;

SET @refund_evidence_exists = (
    SELECT COUNT(*) FROM information_schema.STATISTICS
    WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = 'RefundEvidenceV2' AND INDEX_NAME = 'idx_refund_evidence_order'
);
SET @refund_evidence_sql = IF(@refund_evidence_exists = 0,
    'ALTER TABLE RefundEvidenceV2 ADD INDEX idx_refund_evidence_order (order_id, payment_id)',
    'SELECT 1');
PREPARE refund_evidence_statement FROM @refund_evidence_sql;
EXECUTE refund_evidence_statement;
DEALLOCATE PREPARE refund_evidence_statement;

SET @order_settlement_exists = (
    SELECT COUNT(*) FROM information_schema.STATISTICS
    WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = 'Orders' AND INDEX_NAME = 'idx_orders_refund_settlement'
);
SET @order_settlement_sql = IF(@order_settlement_exists = 0,
    'ALTER TABLE Orders ADD INDEX idx_orders_refund_settlement (refund_settlement_status)',
    'SELECT 1');
PREPARE order_settlement_statement FROM @order_settlement_sql;
EXECUTE order_settlement_statement;
DEALLOCATE PREPARE order_settlement_statement;
