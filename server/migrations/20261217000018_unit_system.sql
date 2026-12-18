-- How the user wants distances shown: metric (km) or imperial (mi). Only
-- for display and for texts the server writes (emails, later push); the API
-- itself stays metric.
ALTER TABLE app_user
    ADD COLUMN unit_system text NOT NULL DEFAULT 'metric'
        CHECK (unit_system IN ('metric', 'imperial'));
