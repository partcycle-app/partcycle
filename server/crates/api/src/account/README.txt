Your data from PartCycle
========================

partcycle.json  Everything in one file, for programs.
csv/            The same data as one table per file, for spreadsheets.

Units
-----
Distances and elevation are in metres, moving times in seconds, times in UTC.
Measured values are in millimetres, chain elongation in percent.

Tables
------
account                  Your address and settings
bikes, parts             With the distance and moving time they have ridden so far
mounts                   Which part was on which bike or wheel, and when
rides                    Your rides, with the bike they count for
ride_conflicts           Rides that overlap with another one and wait for your decision
services, measurements   Your service log
service_rules            Your reminders
service_deferrals        Reminders you pushed back
dry_notes                When you noted that a chain sounds dry
wear_limits              The wear limits you chose or set yourself
notifications            What PartCycle told you
notification_deliveries  When it was sent
notification_settings    Which of it you want (only what you changed)
integrations             Linked accounts
gear_mappings            Which bike of another service is which of yours
withheld_rides           Rides a linked service has but does not pass on
dismissed_rides          Rides you deleted, so that they are not imported again
sessions                 Where you are signed in

Tables refer to each other by id: bike_id is a bike, component_id and
parent_id are a bike or a part.

Not in here
-----------
Tracks: PartCycle does not store them. Secrets: login codes, session tokens
and the access to linked accounts. A Strava export you uploaded but have not
applied yet; it is deleted after a day.
