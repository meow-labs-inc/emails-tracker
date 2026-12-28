module Api
  ( getSettings
  , setTgEnabled
  , listPixels
  , updatePixel
  , listEvents
  , matchMailsuite
  , listMailsuite
  , deleteMailsuiteById
  , clearMailsuiteForPixel
  , listBehaviors
  , rebuildBehaviors
  ) where

import Prelude

import Control.Promise (Promise, toAffE)
import Data.Argonaut.Core (Json, jsonEmptyObject, stringify)
import Data.Argonaut.Decode (JsonDecodeError, decodeJson, printJsonDecodeError, (.:), (.:?))
import Data.Argonaut.Encode ((:=), (~>))
import Data.Bifunctor (lmap)
import Data.Either (Either(..))
import Data.Map as Map
import Data.Maybe (Maybe(..))
import Data.Nullable (Nullable, toNullable)
import Effect (Effect)
import Effect.Aff (Aff, attempt)
import Effect.Exception (message)
import Interop (encodeURIComponent)
import Types
  ( BehaviorMap
  , EventWithMatchCodec(..)
  , EventsResponse
  , MailsuiteEventRow
  , MailsuiteEventRowCodec(..)
  , MatchRequest
  , MatchResponse
  , MatchedItemCodec(..)
  , PixelRow
  , PixelRowCodec(..)
  , PixelSummary
  , PixelSummaryCodec(..)
  , RebuildBehaviorsResponse
  , RecipientBehaviorCodec(..)
  , SettingsResponse
  , UpdatePixelRequest
  , decodeSettingsResponse
  , encodeMatchRequest
  , encodeUpdatePixelRequest
  )

foreign import fetchJsonImpl
  :: String -> String -> Nullable String -> Effect (Promise Json)

requestJson :: String -> String -> Maybe Json -> Aff (Either String Json)
requestJson method url body = do
  res <- attempt $ toAffE $ fetchJsonImpl method url (toNullable (map stringify body))
  pure $ lmap message res

decodeWith :: forall a. (Json -> Either JsonDecodeError a) -> Either String Json -> Either String a
decodeWith _ (Left err) = Left err
decodeWith f (Right json) = lmap printJsonDecodeError (f json)

getSettings :: Aff (Either String SettingsResponse)
getSettings =
  decodeWith decodeSettingsResponse <$> requestJson "GET" "/admin/api/settings" Nothing

setTgEnabled :: Boolean -> Aff (Either String Unit)
setTgEnabled enabled = do
  let body = "tg_enabled" := enabled ~> jsonEmptyObject
  res <- requestJson "PUT" "/admin/api/settings" (Just body)
  pure $ void res

listPixels :: Aff (Either String (Array PixelSummary))
listPixels =
  decodeWith decode <$> requestJson "GET" "/admin/api/pixels" Nothing
  where
  decode json = do
    obj <- decodeJson json
    arr :: Array PixelSummaryCodec <- obj .: "pixels"
    pure $ map (\(PixelSummaryCodec p) -> p) arr

updatePixel :: String -> UpdatePixelRequest -> Aff (Either String PixelRow)
updatePixel pixelId req =
  decodeWith decode <$> requestJson "PATCH" url (Just (encodeUpdatePixelRequest req))
  where
  url = "/admin/api/pixel?id=" <> encodeURIComponent pixelId
  decode json = do
    obj <- decodeJson json
    PixelRowCodec row <- obj .: "pixel"
    pure row

listEvents :: String -> Int -> Int -> Aff (Either String EventsResponse)
listEvents pixelId limit offset =
  decodeWith decode <$> requestJson "GET" url Nothing
  where
  url =
    "/admin/api/events?pixel_id=" <> encodeURIComponent pixelId
      <> "&limit=" <> show limit
      <> "&offset=" <> show offset
  decode json = do
    obj <- decodeJson json
    pid <- obj .: "pixel_id"
    pxOpt :: Maybe PixelRowCodec <- obj .:? "pixel"
    evArr :: Array EventWithMatchCodec <- obj .: "events"
    total <- obj .: "total"
    pure
      { pixelId: pid
      , pixel: map (\(PixelRowCodec p) -> p) pxOpt
      , events: map (\(EventWithMatchCodec e) -> e) evArr
      , total
      }

matchMailsuite :: MatchRequest -> Aff (Either String MatchResponse)
matchMailsuite req =
  decodeWith decode <$> requestJson "POST" "/admin/api/mailsuite/match" (Just (encodeMatchRequest req))
  where
  decode json = do
    obj <- decodeJson json
    pixelId <- obj .: "pixel_id"
    pixelExists <- obj .: "pixel_exists"
    windowSecs <- obj .: "window_secs"
    committed <- obj .: "committed"
    totalIncoming <- obj .: "total_incoming"
    totalPixelEvents <- obj .: "total_pixel_events"
    matchedCount <- obj .: "matched_count"
    alreadyMatchedCount <- obj .: "already_matched_count"
    unmatchedCount <- obj .: "unmatched_count"
    insertedCount <- obj .: "inserted_count"
    itemCodecs :: Array MatchedItemCodec <- obj .: "items"
    pure
      { pixelId
      , pixelExists
      , windowSecs
      , committed
      , totalIncoming
      , totalPixelEvents
      , matchedCount
      , alreadyMatchedCount
      , unmatchedCount
      , insertedCount
      , items: map (\(MatchedItemCodec i) -> i) itemCodecs
      }

listMailsuite :: Maybe String -> Aff (Either String (Array MailsuiteEventRow))
listMailsuite maybePixelId =
  decodeWith decode <$> requestJson "GET" url Nothing
  where
  url = case maybePixelId of
    Just pid | pid /= "" -> "/admin/api/mailsuite?pixel_id=" <> encodeURIComponent pid
    _ -> "/admin/api/mailsuite"
  decode json = do
    obj <- decodeJson json
    arr :: Array MailsuiteEventRowCodec <- obj .: "events"
    pure $ map (\(MailsuiteEventRowCodec r) -> r) arr

deleteMailsuiteById :: Int -> Aff (Either String Unit)
deleteMailsuiteById id = do
  res <- requestJson "DELETE" ("/admin/api/mailsuite?id=" <> show id) Nothing
  pure $ void res

clearMailsuiteForPixel :: String -> Aff (Either String Unit)
clearMailsuiteForPixel pixelId = do
  res <- requestJson "DELETE" ("/admin/api/mailsuite?pixel_id=" <> encodeURIComponent pixelId) Nothing
  pure $ void res

listBehaviors :: Aff (Either String BehaviorMap)
listBehaviors =
  decodeWith decode <$> requestJson "GET" "/admin/api/behaviors" Nothing
  where
  decode json = do
    obj <- decodeJson json
    raw :: Map.Map String RecipientBehaviorCodec <- obj .: "behaviors"
    pure $ map (\(RecipientBehaviorCodec b) -> b) raw

rebuildBehaviors :: Aff (Either String RebuildBehaviorsResponse)
rebuildBehaviors =
  decodeWith decode <$> requestJson "POST" "/admin/api/behaviors/rebuild" Nothing
  where
  decode json = do
    obj <- decodeJson json
    rebuiltCount <- obj .: "rebuilt_count"
    raw :: Map.Map String RecipientBehaviorCodec <- obj .: "behaviors"
    pure { rebuiltCount, behaviors: map (\(RecipientBehaviorCodec b) -> b) raw }
