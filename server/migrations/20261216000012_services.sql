-- Maintenance records and measurements through the API.
--
-- A measurement taken while servicing (e.g. chain elongation when waxing)
-- points to that service. Deleting the service keeps the measurement.
ALTER TABLE measurement
    ADD COLUMN service_event_id uuid REFERENCES service_event (id) ON DELETE SET NULL;

CREATE INDEX measurement_service_event_idx ON measurement (service_event_id)
    WHERE service_event_id IS NOT NULL;
