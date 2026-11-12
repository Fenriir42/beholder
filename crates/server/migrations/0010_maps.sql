-- Exploration maps of each campaign, with rooms, cells and notes (body is a postcard ExploreMap).
CREATE TABLE maps (
    id          BLOB PRIMARY KEY,
    campaign_id BLOB NOT NULL REFERENCES campaigns(id) ON DELETE CASCADE,
    body        BLOB NOT NULL
);
CREATE INDEX maps_campaign ON maps(campaign_id);
