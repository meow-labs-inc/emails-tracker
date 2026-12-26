module Main where

import Prelude

import App as App
import Data.Maybe (Maybe(..))
import Effect (Effect)
import Halogen.Aff as HA
import Halogen.VDom.Driver (runUI)
import Web.DOM.ParentNode (QuerySelector(..))

main :: Effect Unit
main = HA.runHalogenAff do
  HA.awaitLoad
  maybeRoot <- HA.selectElement (QuerySelector "#app")
  case maybeRoot of
    Just root -> void $ runUI App.component unit root
    Nothing -> do
      body <- HA.awaitBody
      void $ runUI App.component unit body
