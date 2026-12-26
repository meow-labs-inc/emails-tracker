module Interop
  ( extractFileText
  , zonedToUtcMs
  , isoFromUtcMs
  , parseDateMs
  , formatLocalTime
  , encodeURIComponent
  , confirmDialog
  , clickElementById
  , getDraggedFiles
  , getInputFiles
  , resetInputValueById
  ) where

import Prelude

import Control.Promise (Promise, toAffE)
import Data.Bifunctor (lmap)
import Data.Either (Either)
import Data.Maybe (Maybe)
import Data.Nullable (Nullable, toMaybe)
import Effect (Effect)
import Effect.Aff (Aff, attempt)
import Effect.Exception (message)
import Web.Event.Event (Event)
import Web.File.File (File)

foreign import extractFileTextImpl :: File -> Effect (Promise String)

extractFileText :: File -> Aff (Either String String)
extractFileText file = lmap message <$> attempt (toAffE (extractFileTextImpl file))

foreign import zonedToUtcMs :: Int -> Int -> Int -> Int -> Int -> Int -> String -> Number

foreign import isoFromUtcMs :: Number -> String

foreign import parseDateMsImpl :: String -> Nullable Number

parseDateMs :: String -> Maybe Number
parseDateMs = toMaybe <<< parseDateMsImpl

foreign import formatLocalTime :: String -> String

foreign import encodeURIComponentImpl :: String -> String

encodeURIComponent :: String -> String
encodeURIComponent = encodeURIComponentImpl

foreign import confirmDialog :: String -> Effect Boolean

foreign import clickElementById :: String -> Effect Unit

foreign import getDraggedFiles :: Event -> Effect (Array File)

foreign import getInputFiles :: Event -> Effect (Array File)

foreign import resetInputValueById :: String -> Effect Unit
