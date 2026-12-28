module Types where

import Prelude

import Data.Argonaut.Core (Json, jsonEmptyObject)
import Data.Argonaut.Decode (class DecodeJson, JsonDecodeError, decodeJson, (.:), (.:?))
import Data.Argonaut.Encode (class EncodeJson, (:=), (~>))
import Data.Array as Array
import Data.Either (Either)
import Data.Map as Map
import Data.Maybe (Maybe(..), fromMaybe)
import Data.Tuple (Tuple(..))
import Foreign.Object as Object

type SettingsResponse =
  { tgEnabled :: Boolean
  , authConfigured :: Boolean
  }

decodeSettingsResponse :: Json -> Either JsonDecodeError SettingsResponse
decodeSettingsResponse json = do
  obj <- decodeJson json
  tgEnabled <- obj .: "tg_enabled"
  authConfigured <- obj .: "auth_configured"
  pure { tgEnabled, authConfigured }

type PixelSummary =
  { id :: String
  , label :: Maybe String
  , recipient :: Maybe String
  , notifyTg :: Int
  , createdAt :: String
  , eventCount :: Int
  , matchedCount :: Int
  , lastEventTs :: Maybe Number
  , lastEventUtc :: Maybe String
  }

newtype PixelSummaryCodec = PixelSummaryCodec PixelSummary

instance DecodeJson PixelSummaryCodec where
  decodeJson json = do
    obj <- decodeJson json
    id <- obj .: "id"
    label <- obj .:? "label"
    recipient <- obj .:? "recipient"
    notifyTg <- obj .: "notify_tg"
    createdAt <- obj .: "created_at"
    eventCount <- obj .: "event_count"
    matchedCount <- obj .: "matched_count"
    lastEventTs <- obj .:? "last_event_ts"
    lastEventUtc <- obj .:? "last_event_utc"
    pure $ PixelSummaryCodec
      { id, label, recipient, notifyTg, createdAt, eventCount, matchedCount, lastEventTs, lastEventUtc }

type PixelRow =
  { id :: String
  , label :: Maybe String
  , recipient :: Maybe String
  , notifyTg :: Int
  , createdAt :: String
  }

newtype PixelRowCodec = PixelRowCodec PixelRow

instance DecodeJson PixelRowCodec where
  decodeJson json = do
    obj <- decodeJson json
    id <- obj .: "id"
    label <- obj .:? "label"
    recipient <- obj .:? "recipient"
    notifyTg <- obj .: "notify_tg"
    createdAt <- obj .: "created_at"
    pure $ PixelRowCodec { id, label, recipient, notifyTg, createdAt }

type ProviderTag =
  { id :: String
  , label :: String
  }

newtype ProviderTagCodec = ProviderTagCodec ProviderTag

instance DecodeJson ProviderTagCodec where
  decodeJson json = do
    obj <- decodeJson json
    id <- obj .: "id"
    label <- obj .: "label"
    pure $ ProviderTagCodec { id, label }

type EventRow =
  { id :: Int
  , pixelId :: String
  , ts :: Number
  , timeUtc :: String
  , path :: Maybe String
  , ip :: Maybe String
  , xff :: Maybe String
  , xrip :: Maybe String
  , via :: Maybe String
  , forwarded :: Maybe String
  , country :: Maybe String
  , region :: Maybe String
  , city :: Maybe String
  , postal :: Maybe String
  , isp :: Maybe String
  , asn :: Maybe Int
  , lang :: Maybe String
  , ua :: Maybe String
  , referer :: Maybe String
  , tags :: Array ProviderTag
  }

newtype EventRowCodec = EventRowCodec EventRow

instance DecodeJson EventRowCodec where
  decodeJson json = do
    obj <- decodeJson json
    id <- obj .: "id"
    pixelId <- obj .: "pixel_id"
    ts <- obj .: "ts"
    timeUtc <- obj .: "time_utc"
    path <- obj .:? "path"
    ip <- obj .:? "ip"
    xff <- obj .:? "xff"
    xrip <- obj .:? "xrip"
    via <- obj .:? "via"
    forwarded <- obj .:? "forwarded"
    country <- obj .:? "country"
    region <- obj .:? "region"
    city <- obj .:? "city"
    postal <- obj .:? "postal"
    isp <- obj .:? "isp"
    asn <- obj .:? "asn"
    lang <- obj .:? "lang"
    ua <- obj .:? "ua"
    referer <- obj .:? "referer"
    tagsOpt <- obj .:? "tags"
    let tags = fromMaybe [] $ map (map (\(ProviderTagCodec t) -> t)) tagsOpt
    pure $ EventRowCodec
      { id, pixelId, ts, timeUtc, path, ip, xff, xrip, via, forwarded
      , country, region, city, postal, isp, asn, lang, ua, referer, tags
      }

type EventWithMatch =
  { id :: Int
  , pixelId :: String
  , ts :: Number
  , timeUtc :: String
  , path :: Maybe String
  , ip :: Maybe String
  , xff :: Maybe String
  , xrip :: Maybe String
  , via :: Maybe String
  , forwarded :: Maybe String
  , country :: Maybe String
  , region :: Maybe String
  , city :: Maybe String
  , postal :: Maybe String
  , isp :: Maybe String
  , asn :: Maybe Int
  , lang :: Maybe String
  , ua :: Maybe String
  , referer :: Maybe String
  , tags :: Array ProviderTag
  , msId :: Maybe Int
  , msTs :: Maybe Number
  , msTimeUtc :: Maybe String
  , msRecipient :: Maybe String
  , msRecipientEmail :: Maybe String
  , msSubject :: Maybe String
  , msEventType :: Maybe String
  }

newtype EventWithMatchCodec = EventWithMatchCodec EventWithMatch

instance DecodeJson EventWithMatchCodec where
  decodeJson json = do
    obj <- decodeJson json
    id <- obj .: "id"
    pixelId <- obj .: "pixel_id"
    ts <- obj .: "ts"
    timeUtc <- obj .: "time_utc"
    path <- obj .:? "path"
    ip <- obj .:? "ip"
    xff <- obj .:? "xff"
    xrip <- obj .:? "xrip"
    via <- obj .:? "via"
    forwarded <- obj .:? "forwarded"
    country <- obj .:? "country"
    region <- obj .:? "region"
    city <- obj .:? "city"
    postal <- obj .:? "postal"
    isp <- obj .:? "isp"
    asn <- obj .:? "asn"
    lang <- obj .:? "lang"
    ua <- obj .:? "ua"
    referer <- obj .:? "referer"
    tagsOpt <- obj .:? "tags"
    let tags = fromMaybe [] $ map (map (\(ProviderTagCodec t) -> t)) tagsOpt
    msId <- obj .:? "ms_id"
    msTs <- obj .:? "ms_ts"
    msTimeUtc <- obj .:? "ms_time_utc"
    msRecipient <- obj .:? "ms_recipient"
    msRecipientEmail <- obj .:? "ms_recipient_email"
    msSubject <- obj .:? "ms_subject"
    msEventType <- obj .:? "ms_event_type"
    pure $ EventWithMatchCodec
      { id, pixelId, ts, timeUtc, path, ip, xff, xrip, via, forwarded
      , country, region, city, postal, isp, asn, lang, ua, referer, tags
      , msId, msTs, msTimeUtc, msRecipient, msRecipientEmail, msSubject, msEventType
      }

type EventsResponse =
  { pixelId :: String
  , pixel :: Maybe PixelRow
  , events :: Array EventWithMatch
  , total :: Int
  }

type IncomingMailsuiteEvent =
  { ts :: Number
  , timeUtc :: String
  , recipient :: Maybe String
  , subject :: Maybe String
  , eventType :: Maybe String
  , hasSeconds :: Boolean
  }

newtype IncomingMailsuiteEventCodec = IncomingMailsuiteEventCodec IncomingMailsuiteEvent

instance EncodeJson IncomingMailsuiteEventCodec where
  encodeJson (IncomingMailsuiteEventCodec e) =
    "ts" := e.ts
      ~> "time_utc" := e.timeUtc
      ~> "recipient" := e.recipient
      ~> "subject" := e.subject
      ~> "event_type" := e.eventType
      ~> "has_seconds" := e.hasSeconds
      ~> jsonEmptyObject

instance DecodeJson IncomingMailsuiteEventCodec where
  decodeJson json = do
    obj <- decodeJson json
    ts <- obj .: "ts"
    timeUtc <- obj .: "time_utc"
    recipient <- obj .:? "recipient"
    subject <- obj .:? "subject"
    eventType <- obj .:? "event_type"
    hasSeconds <- obj .: "has_seconds"
    pure $ IncomingMailsuiteEventCodec { ts, timeUtc, recipient, subject, eventType, hasSeconds }

type MatchedItem =
  { incoming :: IncomingMailsuiteEvent
  , status :: String
  , matchedEvent :: Maybe EventRow
  , deltaSecs :: Maybe Number
  , savedId :: Maybe Int
  }

newtype MatchedItemCodec = MatchedItemCodec MatchedItem

instance DecodeJson MatchedItemCodec where
  decodeJson json = do
    obj <- decodeJson json
    IncomingMailsuiteEventCodec incoming <- obj .: "incoming"
    status <- obj .: "status"
    matchedEventOpt <- obj .:? "matched_event"
    let matchedEvent = map (\(EventRowCodec r) -> r) matchedEventOpt
    deltaSecs <- obj .:? "delta_secs"
    savedId <- obj .:? "saved_id"
    pure $ MatchedItemCodec { incoming, status, matchedEvent, deltaSecs, savedId }

type MatchResponse =
  { pixelId :: String
  , pixelExists :: Boolean
  , windowSecs :: Int
  , committed :: Boolean
  , totalIncoming :: Int
  , totalPixelEvents :: Int
  , matchedCount :: Int
  , alreadyMatchedCount :: Int
  , unmatchedCount :: Int
  , insertedCount :: Int
  , items :: Array MatchedItem
  }

type MatchRequest =
  { pixelId :: String
  , windowSecs :: Int
  , commit :: Boolean
  , saveUnmatched :: Boolean
  , updatePixelMeta :: Boolean
  , subject :: Maybe String
  , sentTo :: Maybe String
  , events :: Array IncomingMailsuiteEvent
  }

encodeMatchRequest :: MatchRequest -> Json
encodeMatchRequest r =
  "pixel_id" := r.pixelId
    ~> "window_secs" := r.windowSecs
    ~> "commit" := r.commit
    ~> "save_unmatched" := r.saveUnmatched
    ~> "update_pixel_meta" := r.updatePixelMeta
    ~> "subject" := r.subject
    ~> "sent_to" := r.sentTo
    ~> "events" := map IncomingMailsuiteEventCodec r.events
    ~> jsonEmptyObject

type MailsuiteEventRow =
  { id :: Int
  , ts :: Number
  , timeUtc :: String
  , recipient :: Maybe String
  , recipientEmail :: Maybe String
  , subject :: Maybe String
  , eventType :: Maybe String
  , matchedEventId :: Maybe Int
  , pixelId :: Maybe String
  , eventTimeUtc :: Maybe String
  , eventIp :: Maybe String
  }

newtype MailsuiteEventRowCodec = MailsuiteEventRowCodec MailsuiteEventRow

instance DecodeJson MailsuiteEventRowCodec where
  decodeJson json = do
    obj <- decodeJson json
    id <- obj .: "id"
    ts <- obj .: "ts"
    timeUtc <- obj .: "time_utc"
    recipient <- obj .:? "recipient"
    recipientEmail <- obj .:? "recipient_email"
    subject <- obj .:? "subject"
    eventType <- obj .:? "event_type"
    matchedEventId <- obj .:? "matched_event_id"
    pixelId <- obj .:? "pixel_id"
    eventTimeUtc <- obj .:? "event_time_utc"
    eventIp <- obj .:? "event_ip"
    pure $ MailsuiteEventRowCodec
      { id, ts, timeUtc, recipient, recipientEmail, subject, eventType, matchedEventId, pixelId, eventTimeUtc, eventIp }

type ClientBehavior =
  { id :: String
  , label :: String
  , count :: Int
  , probability :: Number
  , lastTs :: Number
  , lastUtc :: String
  }

newtype ClientBehaviorValueCodec = ClientBehaviorValueCodec
  { label :: String
  , count :: Int
  , probability :: Number
  , lastTs :: Number
  , lastUtc :: String
  }

instance DecodeJson ClientBehaviorValueCodec where
  decodeJson json = do
    obj <- decodeJson json
    label <- obj .: "label"
    count <- obj .: "count"
    probability <- obj .: "probability"
    lastTs <- obj .: "last_ts"
    lastUtc <- obj .: "last_utc"
    pure $ ClientBehaviorValueCodec { label, count, probability, lastTs, lastUtc }

type RecipientBehavior =
  { email :: String
  , totalEvents :: Int
  , clients :: Array ClientBehavior
  , updatedAt :: String
  }

newtype RecipientBehaviorCodec = RecipientBehaviorCodec RecipientBehavior

instance DecodeJson RecipientBehaviorCodec where
  decodeJson json = do
    obj <- decodeJson json
    email <- obj .: "email"
    totalEvents <- obj .: "total_events"
    updatedAt <- obj .: "updated_at"
    clientsObj :: Object.Object ClientBehaviorValueCodec <- obj .: "clients"
    let
      entries = Object.toUnfoldable clientsObj :: Array (Tuple String ClientBehaviorValueCodec)
      toClient (Tuple cid (ClientBehaviorValueCodec v)) =
        { id: cid
        , label: v.label
        , count: v.count
        , probability: v.probability
        , lastTs: v.lastTs
        , lastUtc: v.lastUtc
        }
      clients =
        Array.sortBy
          (\a b -> compare b.probability a.probability <> compare b.lastTs a.lastTs)
          (map toClient entries)
    pure $ RecipientBehaviorCodec { email, totalEvents, clients, updatedAt }

type BehaviorMap = Map.Map String RecipientBehavior

decodeBehaviorMap :: Json -> Either JsonDecodeError BehaviorMap
decodeBehaviorMap json = do
  raw :: Object.Object RecipientBehaviorCodec <- decodeJson json
  let entries = Object.toUnfoldable raw :: Array (Tuple String RecipientBehaviorCodec)
  pure $ Map.fromFoldable $ map (\(Tuple k (RecipientBehaviorCodec b)) -> Tuple k b) entries

type RebuildBehaviorsResponse =
  { rebuiltCount :: Int
  , behaviors :: BehaviorMap
  }

decodeBehaviorsField :: Json -> Either JsonDecodeError BehaviorMap
decodeBehaviorsField json = do
  obj <- decodeJson json
  behJson <- obj .: "behaviors"
  decodeBehaviorMap behJson

decodeRebuildBehaviorsResponse :: Json -> Either JsonDecodeError RebuildBehaviorsResponse
decodeRebuildBehaviorsResponse json = do
  obj <- decodeJson json
  rebuiltCount <- obj .: "rebuilt_count"
  behJson <- obj .: "behaviors"
  behaviors <- decodeBehaviorMap behJson
  pure { rebuiltCount, behaviors }

type UpdatePixelRequest =
  { label :: Maybe String
  , recipient :: Maybe String
  , notifyTg :: Maybe Boolean
  }

encodeUpdatePixelRequest :: UpdatePixelRequest -> Json
encodeUpdatePixelRequest r =
  let
    base = jsonEmptyObject
    withNotify = case r.notifyTg of
      Nothing -> base
      Just b -> "notify_tg" := b ~> base
    withRecip = case r.recipient of
      Nothing -> withNotify
      Just s -> "recipient" := s ~> withNotify
    withLabel = case r.label of
      Nothing -> withRecip
      Just s -> "label" := s ~> withRecip
  in
    withLabel
