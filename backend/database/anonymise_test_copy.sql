-- start-services runs this on SUDATTAS_CLONED, the copy of the shop that the tests use, so that
-- no test can reach a real customer. Never run it on SUDATTAS.

-- Unsent emails and push messages, and unprocessed provider messages.
DELETE FROM OutboxEvents;
DELETE FROM WebhookVerificationV2;
DELETE FROM Sessions;

UPDATE Users SET
    Username = CONCAT('user', UserID),
    Email = CONCAT('user', UserID, '@example.invalid'),
    google_sub = IF(google_sub IS NULL, NULL, CONCAT('google-', UserID)),
    password_hash = IF(password_hash IS NULL, NULL, 'removed'),
    FullName = CONCAT('Test Customer ', UserID),
    first_name = NULL,
    last_name = NULL,
    date_of_birth = NULL,
    Phone = NULL,
    Address = NULL;

UPDATE ShippingAddresses SET
    RecipientName = 'Test Customer',
    PhoneNumber = '9000000000',
    Road = 'Test Road',
    ApartmentNoOrName = NULL;

UPDATE NewsletterSubscribers SET Email = CONCAT('subscriber', SubscriberID, '@example.invalid');

UPDATE Invoices SET
    pdf_blob = '',
    snapshot_json = JSON_SET(snapshot_json,
        '$.customer_name', 'Test Customer',
        '$.customer_email', CONCAT('user', user_id, '@example.invalid'),
        '$.shipping_address_snapshot', 'Test Road');

UPDATE WebhookEvents SET payload = JSON_OBJECT();
